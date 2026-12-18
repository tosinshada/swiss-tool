//! Which tools and actions the search box lists for a query, in which order.

use crate::catalog::{TOOLS, Tool};

/// The search box's filter tabs, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    All,
    Tools,
    Actions,
    Recent,
    Favourites,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::All,
        Tab::Tools,
        Tab::Actions,
        Tab::Recent,
        Tab::Favourites,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::All => "All",
            Tab::Tools => "Tools",
            Tab::Actions => "Actions",
            Tab::Recent => "Recent",
            Tab::Favourites => "Favourites",
        }
    }

    /// The next tab, wrapping round; `back` goes the other way.
    pub fn step(self, back: bool) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self).unwrap_or(0);
        let n = Tab::ALL.len();
        Tab::ALL[if back { (i + n - 1) % n } else { (i + 1) % n }]
    }
}

/// One row in the results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// An index into the actions passed to [`results`].
    Action(usize),
    Tool(&'static Tool),
}

/// A heading and the rows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub heading: &'static str,
    pub items: Vec<Item>,
}

/// What to list for `query` on `tab`. `actions` are the quick actions' labels; `recent` is most
/// recent first; `favourites` is in the order they were added.
pub fn results(
    query: &str,
    tab: Tab,
    actions: &[&str],
    recent: &[&'static Tool],
    favourites: &[&'static Tool],
) -> Vec<Section> {
    let query = query.trim().to_lowercase();
    let matching_actions = || -> Vec<Item> {
        actions
            .iter()
            .enumerate()
            .filter(|(_, label)| query.is_empty() || label.to_lowercase().contains(&query))
            .map(|(i, _)| Item::Action(i))
            .collect()
    };
    let filtered = |tools: &[&'static Tool]| -> Vec<Item> {
        tools
            .iter()
            .filter(|t| query.is_empty() || rank(t, &query).is_some())
            .map(|t| Item::Tool(t))
            .collect()
    };
    let ranked = || -> Vec<Item> {
        let mut scored: Vec<(u8, usize, &'static Tool)> = TOOLS
            .iter()
            .enumerate()
            .filter_map(|(order, t)| Some((rank(t, &query)?, order, t)))
            .collect();
        scored.sort_unstable_by_key(|&(score, order, _)| (score, order));
        scored.into_iter().map(|(_, _, t)| Item::Tool(t)).collect()
    };
    let every_tool = || -> Vec<Item> { TOOLS.iter().map(Item::Tool).collect() };

    let sections = match (tab, query.is_empty()) {
        (Tab::All, true) if recent.is_empty() => vec![
            ("Quick actions", matching_actions()),
            ("All tools", every_tool()),
        ],
        (Tab::All, true) => vec![
            ("Quick actions", matching_actions()),
            ("Recent tools", filtered(recent)),
        ],
        (Tab::All, false) => vec![("Quick actions", matching_actions()), ("Tools", ranked())],
        (Tab::Tools, true) => vec![("All tools", every_tool())],
        (Tab::Tools, false) => vec![("Tools", ranked())],
        (Tab::Actions, _) => vec![("Quick actions", matching_actions())],
        (Tab::Recent, _) => vec![("Recent tools", filtered(recent))],
        (Tab::Favourites, _) => vec![("Favourites", filtered(favourites))],
    };
    sections
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(heading, items)| Section { heading, items })
        .collect()
}

/// How well `tool` matches a lower-case, trimmed, non-empty `query`: lower is better.
fn rank(tool: &Tool, query: &str) -> Option<u8> {
    let name = tool.name.to_lowercase();
    if name.starts_with(query) {
        Some(0)
    } else if words(&name).any(|w| w.starts_with(query)) {
        Some(1)
    } else if tool
        .search_terms
        .iter()
        .any(|term| term.starts_with(query) || words(term).any(|w| w.starts_with(query)))
    {
        Some(2)
    } else if tool.group.title().to_lowercase().contains(query)
        || tool.summary.to_lowercase().contains(query)
    {
        Some(3)
    } else {
        None
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// Every row in `sections`, in order, for keyboard selection.
pub fn flatten(sections: &[Section]) -> Vec<Item> {
    sections
        .iter()
        .flat_map(|s| s.items.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::find;

    const ACTIONS: [&str; 3] = ["Go to Home", "Open Settings", "Add to favourites"];

    fn tool(id: &str) -> &'static Tool {
        find(id).expect("tool exists")
    }

    fn names(sections: &[Section]) -> Vec<String> {
        flatten(sections)
            .into_iter()
            .map(|item| match item {
                Item::Action(i) => ACTIONS[i].to_owned(),
                Item::Tool(t) => t.name.to_owned(),
            })
            .collect()
    }

    fn headings(sections: &[Section]) -> Vec<&'static str> {
        sections.iter().map(|s| s.heading).collect()
    }

    #[test]
    fn empty_query_lists_actions_then_recent_tools() {
        let recent = [tool("base64"), tool("jwt")];
        let r = results("", Tab::All, &ACTIONS, &recent, &[]);
        assert_eq!(headings(&r), ["Quick actions", "Recent tools"]);
        assert_eq!(
            names(&r),
            [
                "Go to Home",
                "Open Settings",
                "Add to favourites",
                "Base64",
                "JWT"
            ]
        );
    }

    #[test]
    fn empty_query_without_history_lists_every_tool() {
        let r = results("  ", Tab::All, &ACTIONS, &[], &[]);
        assert_eq!(headings(&r), ["Quick actions", "All tools"]);
        assert_eq!(flatten(&r).len(), ACTIONS.len() + TOOLS.len());
        assert_eq!(r[1].items[0], Item::Tool(&TOOLS[0]));
    }

    #[test]
    fn name_prefix_comes_first() {
        let r = results("base", Tab::All, &ACTIONS, &[], &[]);
        assert_eq!(names(&r)[0], "Base64");
        let r = results("BASE", Tab::Tools, &ACTIONS, &[], &[]);
        assert_eq!(names(&r)[0], "Base64");
    }

    #[test]
    fn search_terms_match() {
        let r = results("b64", Tab::All, &ACTIONS, &[], &[]);
        assert_eq!(names(&r), ["Base64"]);
        let r = results("sha256", Tab::Tools, &ACTIONS, &[], &[]);
        assert_eq!(names(&r), ["Hash"]);
    }

    #[test]
    fn ranking_order_then_sidebar_order() {
        // "Number base" has a word starting with "base"; "Base64" starts with it.
        let r = results("base", Tab::Tools, &ACTIONS, &[], &[]);
        assert_eq!(names(&r)[..2], ["Base64", "Number base"]);
        // "decode" is a search term of Base64, URL, then a summary word of JWT and HTML entities.
        let r = results("decode", Tab::Tools, &ACTIONS, &[], &[]);
        let order = names(&r);
        assert_eq!(order[..2], ["Base64", "URL"]);
        assert!(order.contains(&"JWT".to_owned()));
    }

    #[test]
    fn group_and_summary_match_last() {
        let r = results("security", Tab::Tools, &ACTIONS, &[], &[]);
        assert_eq!(
            names(&r),
            [
                "JWT",
                "Certificate viewer",
                "Key generator",
                "Hash",
                "Password generator"
            ]
        );
    }

    #[test]
    fn no_matches_gives_no_sections() {
        assert!(results("zzz", Tab::All, &ACTIONS, &[], &[]).is_empty());
    }

    #[test]
    fn actions_match_by_label() {
        let r = results("fav", Tab::All, &ACTIONS, &[], &[]);
        assert_eq!(names(&r), ["Add to favourites"]);
        let r = results("", Tab::Actions, &ACTIONS, &[tool("jwt")], &[]);
        assert_eq!(names(&r), ACTIONS);
    }

    #[test]
    fn recent_and_favourite_tabs_filter_their_lists() {
        let favourites = [tool("base64"), tool("jwt")];
        let r = results("", Tab::Favourites, &ACTIONS, &[], &favourites);
        assert_eq!(names(&r), ["Base64", "JWT"]);
        let r = results("jw", Tab::Favourites, &ACTIONS, &[], &favourites);
        assert_eq!(names(&r), ["JWT"]);
        let recent = [tool("hash"), tool("qr")];
        let r = results("", Tab::Recent, &ACTIONS, &recent, &favourites);
        assert_eq!(names(&r), ["Hash", "QR code"]);
        assert!(results("", Tab::Favourites, &ACTIONS, &[], &[]).is_empty());
    }

    #[test]
    fn tools_tab_with_empty_query_lists_every_tool() {
        let r = results("", Tab::Tools, &ACTIONS, &[tool("jwt")], &[]);
        assert_eq!(headings(&r), ["All tools"]);
        assert_eq!(flatten(&r).len(), TOOLS.len());
    }

    #[test]
    fn tabs_step_and_wrap() {
        assert_eq!(Tab::All.step(false), Tab::Tools);
        assert_eq!(Tab::Favourites.step(false), Tab::All);
        assert_eq!(Tab::All.step(true), Tab::Favourites);
    }
}
