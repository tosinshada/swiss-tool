//! The tree view's state: the index over the document, the branches loaded so far, and search.

use std::sync::Arc;

use rune::{Key, KeyEvent, Latest, LiveRegion, PointerPress, TextEdit, Tx, Waker};
use rune_kit::TreeModel;
use swiss_core::json_tree::{Index, Kind, MAX_ROWS};

use crate::State;
use crate::ui;

/// Documents with more values than this are searched on a worker.
const SEARCH_ON_WORKER: usize = 20_000;
/// A value is cut to this many characters in its row.
const SHOWN: usize = 200;

/// The key of the tree, and of its search box.
pub const TREE: &str = "json-tree";
pub const SEARCH: &str = "json-tree-search";

/// What a row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// `name: value`, which is also what a screen reader says.
    pub label: String,
    /// Where the name ends in `label`.
    pub name: usize,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

pub struct Browse {
    index: Option<Arc<Index>>,
    pub model: TreeModel<Row>,
    /// Said when Expand all stopped before the last level.
    pub note: Option<String>,
    pub query: TextEdit,
    /// Every match, and which one was gone to last.
    pub matches: Vec<usize>,
    pub current: Option<usize>,
    pub searching: bool,
    /// A step asked for while the search was still running.
    pending: Option<Step>,
    /// The row whose menu is open, and where.
    pub menu: Option<(usize, PointerPress)>,
    searches: Latest<Vec<usize>>,
}

impl Default for Browse {
    fn default() -> Self {
        Browse {
            index: None,
            model: TreeModel::new().key(TREE),
            note: None,
            query: TextEdit::new(""),
            matches: Vec::new(),
            current: None,
            searching: false,
            pending: None,
            menu: None,
            searches: Latest::default(),
        }
    }
}

impl Browse {
    pub fn set_waker(&mut self, waker: Waker) {
        self.searches.set_waker(waker);
    }

    /// Shows another document, or none, with its first level open.
    pub fn show(&mut self, index: Option<Arc<Index>>) {
        self.index = index;
        self.first_level();
        self.search();
    }

    fn first_level(&mut self) {
        self.model.clear();
        self.note = None;
        self.menu = None;
        let Some(index) = self.index.clone() else {
            return;
        };
        if index.count(0) == 0 {
            // A plain value, `{}` or `[]` is one row.
            self.insert(&index, None, 0);
        } else {
            self.load(&index, 0);
        }
    }

    fn insert(&mut self, index: &Index, parent: Option<usize>, id: usize) {
        let mut label = index.name(id);
        let name = label.len();
        label.push_str(": ");
        label.push_str(&index.summary(id, SHOWN));
        let row = Row {
            label,
            name,
            kind: index.kind(id),
        };
        let parent = parent.map(|p| p.to_string());
        if index.count(id) > 0 {
            self.model
                .insert_branch(parent.as_deref(), id.to_string(), row);
        } else {
            self.model.insert(parent.as_deref(), id.to_string(), row);
        }
    }

    /// Adds the members or items of `id`, unless they are there.
    fn load(&mut self, index: &Index, id: usize) {
        if id > 0 && self.model.has_children(&id.to_string()) {
            return;
        }
        for child in index.children(id) {
            self.insert(index, (id > 0).then_some(id), child);
        }
    }

    fn open(&mut self, index: &Index, id: usize) {
        self.load(index, id);
        self.model.set_expanded(&id.to_string(), true);
    }

    /// Loads a branch the user opened.
    pub fn opened(&mut self, id: &str) {
        if let (Some(index), Ok(id)) = (self.index.clone(), id.parse()) {
            self.load(&index, id);
        }
    }

    pub fn expand_all(&mut self) {
        let Some(index) = self.index.clone() else {
            return;
        };
        let selected = self.model.cursor().map(str::to_owned);
        self.first_level();
        let (levels, all) = index.levels(MAX_ROWS);
        for id in index.branches(levels) {
            if id > 0 {
                self.open(&index, id);
            }
        }
        if let Some(id) = selected {
            self.model.select(&id);
        }
        if !all {
            self.note = Some(format!(
                "Opened {levels} level{}. Opening more would show over {} rows.",
                if levels == 1 { "" } else { "s" },
                ui::thousands(MAX_ROWS as u64)
            ));
        }
    }

    pub fn collapse_all(&mut self) {
        self.model.collapse_all();
        self.note = None;
    }

    /// The selected value.
    pub fn selected(&self) -> Option<usize> {
        self.model.cursor()?.parse().ok()
    }

    pub fn index(&self) -> Option<&Index> {
        self.index.as_deref()
    }

    /// Finds the query's matches again.
    pub fn search(&mut self) {
        self.current = None;
        self.pending = None;
        self.searching = false;
        self.searches.cancel();
        let query = self.query.text.clone();
        self.matches = match &self.index {
            Some(index) if index.len() > SEARCH_ON_WORKER && !query.is_empty() => {
                self.searching = true;
                self.searches
                    .request(index.clone(), move |index| index.search(&query));
                Vec::new()
            }
            Some(index) => index.search(&query),
            None => Vec::new(),
        };
    }

    /// "3 of 12", "12 matches" before going to one, or "No matches".
    pub fn count(&self) -> String {
        let total = ui::thousands(self.matches.len() as u64);
        match (self.current, self.matches.len()) {
            _ if self.query.text.is_empty() || self.index.is_none() => String::new(),
            _ if self.searching => "Searching…".into(),
            (_, 0) => "No matches".into(),
            (Some(at), _) => format!("{} of {total}", ui::thousands(at as u64 + 1)),
            (None, 1) => "1 match".into(),
            (None, _) => format!("{total} matches"),
        }
    }

    /// Goes to the next or previous match, round from the last to the first.
    pub fn step(&mut self, step: Step, tx: &mut Tx) {
        if self.searching {
            self.pending = Some(step);
            return;
        }
        let total = self.matches.len();
        let Some(index) = self.index.clone().filter(|_| total > 0) else {
            return;
        };
        let at = match (self.current, step) {
            (None, Step::Next) => 0,
            (None, Step::Previous) => total - 1,
            (Some(at), Step::Next) => (at + 1) % total,
            (Some(at), Step::Previous) => (at + total - 1) % total,
        };
        self.current = Some(at);
        let id = self.matches[at];
        for branch in index.ancestors(id) {
            if branch > 0 {
                self.open(&index, branch);
            }
        }
        self.model.reveal(&id.to_string(), tx);
        tx.announce(
            format!("{}: {}", self.count(), index.path(id)),
            LiveRegion::Polite,
        );
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(matches) = self.searches.take() else {
            return false;
        };
        self.matches = matches;
        self.searching = false;
        if let Some(step) = self.pending.take() {
            self.step(step, tx);
        }
        true
    }
}

/// Enter goes to the next match and Shift+Enter to the one before.
pub fn on_search_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    if key.key != Key::Enter || key.mods.ctrl || key.mods.alt {
        return false;
    }
    let step = if key.mods.shift {
        Step::Previous
    } else {
        Step::Next
    };
    s.json.browse.step(step, tx);
    true
}

pub fn copy_path(s: &mut State, tx: &mut Tx) {
    let b = &s.json.browse;
    if let (Some(index), Some(id)) = (b.index(), b.selected()) {
        ui::copy_text(tx, index.path(id), "json-tree-copy-path", |s| {
            &mut s.json.copied
        });
    }
}

pub fn copy_value(s: &mut State, tx: &mut Tx) {
    let b = &s.json.browse;
    if let (Some(index), Some(id)) = (b.index(), b.selected()) {
        let text = index.copy_text(id, s.json.options.indent);
        ui::copy_text(tx, text, "json-tree-copy-value", |s| &mut s.json.copied);
    }
}
