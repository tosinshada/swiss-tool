//! The JSON formatter page.

use rune::{El, PointerPress, Span, Tx, col, el, icon, rich, row, text, text_input};
use rune_kit::{Menu, MenuItem, Tree, TreeItem, TreeStyle};
use swiss_core::catalog::Tool;
use swiss_core::json::Indent;
use swiss_core::json_tree::Kind;

use super::browse::{self, Browse, Row, Step};
use super::{Json, Mode, Outcome};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, CodeInput};

/// The tree's height when the page scrolls.
const STACKED_TREE_HEIGHT: f32 = 420.0;
const ROW_HEIGHT: f32 = 26.0;

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    let j = &s.json;
    let stacked = main_width < ui::STACK_BELOW;
    let o = j.options;
    let mut choices = row()
        .key("json-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "json-mode",
            "Mode",
            &["Format", "Minify", "Tree"],
            o.mode as usize,
            |s, i, _| {
                s.json
                    .set_options(|o| o.mode = [Mode::Format, Mode::Minify, Mode::Tree][i])
            },
            t,
        ));
    if o.mode == Mode::Format {
        choices = choices.child(ui::segmented(
            "json-indent",
            "Indent",
            &["2 spaces", "4 spaces", "Tab"],
            o.indent as usize,
            |s, i, _| {
                s.json.set_options(|o| {
                    o.indent = match i {
                        0 => Indent::Two,
                        1 => Indent::Four,
                        _ => Indent::Tab,
                    }
                })
            },
            t,
        ));
    }
    choices = choices
        .child(ui::switch(
            "json-sort",
            "Sort keys",
            o.sort,
            |s, _| s.json.set_options(|o| o.sort = !o.sort),
            t,
        ))
        .child(el().grow(1.0))
        .child(
            text("Output updates as you type")
                .font(ty::CAPTION)
                .color(t.w.faint),
        );
    let page = col()
        .key("json")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "JSON formatter",
            "Format, minify and check JSON, or browse it as a tree.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices)
        .child(if o.mode == Mode::Tree {
            tree_pair(input_card(j, t), tree_card(s, t, overlays), stacked)
        } else {
            ui::code_pair("json-cards", input_card(j, t), output_card(j, t), stacked)
        });
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn input_card(j: &Json, t: &Theme) -> El {
    let actions = vec![
        ui::button("json-paste", "Paste", true, super::paste, t),
        ui::button(
            "json-clear",
            "Clear",
            true,
            |s: &mut State| s.json.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "json-input",
            label: "JSON to format",
            placeholder: "Paste or type JSON",
            edit: &j.input,
            on_edit: |s| &mut s.json.input,
            on_change: |s, _| s.json.recompute(),
            language: Some("json"),
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("json-input-card", "Input", t)
        .child(ui::card_header("JSON", actions, t))
        .child(editor);
    if let Outcome::Error(e) = &j.outcome {
        let go = ui::button("json-error-go", "Go to error", true, super::go_to_error, t);
        card = card.child(ui::error_line("json-error", &e.to_string(), Some(go), t));
    }
    if let Outcome::Done {
        duplicate: Some(d), ..
    }
    | Outcome::Tree {
        duplicate: Some(d), ..
    } = &j.outcome
    {
        card = card.child(ui::info_line(
            "json-duplicate",
            &format!(
                "“{}” appears more than once in an object, on line {}. Both are kept.",
                d.key, d.line
            ),
            t,
        ));
    }
    if let Some(note) = &j.note {
        card = card.child(ui::note_line("json-note", note, t));
    }
    let status = match &j.outcome {
        Outcome::Done { size, .. } | Outcome::Tree { size, .. } => {
            format!("Valid JSON · {}", ui::file_size(*size as u64))
        }
        _ if j.input.text.is_empty() => String::new(),
        _ => ui::characters(&j.input.text),
    };
    card.child(ui::status("json-status", status, t))
}

fn output_card(j: &Json, t: &Theme) -> El {
    let has = j.output().is_some();
    let actions = vec![
        ui::button("json-save", "Save as file", has, super::save, t),
        ui::primary_copy_button("json-copy", j.copied.is("json-copy"), has, super::copy, t),
    ];
    let heading = match j.options.mode {
        Mode::Format => "Formatted",
        Mode::Minify | Mode::Tree => "Minified",
    };
    let body = match &j.outcome {
        Outcome::Done { text, .. } => {
            ui::code_output("json-output", heading, text, Some("json"), t)
        }
        // Never with this card: Tree has its own.
        Outcome::Tree { .. } | Outcome::Working => ui::hint_box("json-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("json-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box("json-hint", "Paste or type JSON to format it", t),
    };
    let mut card = ui::tool_card("json-output-card", "Output", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Some(note) = &j.output_note {
        card = card.child(ui::note_line("json-output-note", note, t));
    }
    let status = j.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("json-output-status", status, t))
}

/// The JSON beside its tree, which gets the wider part.
fn tree_pair(input: El, tree: El, stacked: bool) -> El {
    if stacked {
        col()
            .key("json-cards")
            .w_full()
            .gap(14.0)
            .child(input.h(ui::STACKED_CARD_HEIGHT))
            .child(tree.h(STACKED_TREE_HEIGHT))
    } else {
        row()
            .key("json-cards")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(14.0)
            .child(input.grow(5.0).w(0.0).h_full())
            .child(tree.grow(7.0).w(0.0).h_full())
    }
}

fn tree_card(s: &State, t: &Theme, overlays: &mut Vec<El>) -> El {
    let j = &s.json;
    let b = &j.browse;
    let has = matches!(j.outcome, Outcome::Tree { .. });
    let actions = vec![
        ui::button(
            "json-tree-expand",
            "Expand all",
            has,
            |s: &mut State| s.json.browse.expand_all(),
            t,
        ),
        ui::button(
            "json-tree-collapse",
            "Collapse all",
            has,
            |s: &mut State| s.json.browse.collapse_all(),
            t,
        ),
    ];
    let mut card = ui::tool_card("json-output-card", "Tree", t)
        .child(ui::card_header("Tree", actions, t))
        .child(search_bar(b, t));
    card = card.child(match &j.outcome {
        Outcome::Tree { .. } => tree(s, t, overlays),
        Outcome::Error(_) => ui::hint_box("json-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box("json-hint", "Paste or type JSON to format it", t),
        Outcome::Done { .. } | Outcome::Working => ui::hint_box("json-hint", "Working…", t),
    });
    if let Some(note) = &b.note {
        card = card.child(ui::info_line("json-tree-note", note, t));
    }
    card.child(selection_bar(j, t))
}

fn search_bar(b: &Browse, t: &Theme) -> El {
    let w = &t.w;
    let input = text_input(&b.query, ty::BODY)
        .key(browse::SEARCH)
        .single_line()
        .label("Search keys and values")
        .placeholder("Search keys and values", w.faint)
        .color(w.text)
        .grow(1.0)
        .min_w(0.0)
        .py(5.0)
        .on_edit(|s: &mut State| &mut s.json.browse.query)
        .on_input_change(|s: &mut State, _: &mut Tx| s.json.browse.search())
        .on_key_preview(browse::on_search_key);
    let boxed = row()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .grow(1.0)
        .min_w(0.0)
        .fill(w.field)
        .radius(4.0)
        .child(icon(&icons::SEARCH, 14.0).color(w.muted))
        .child(input)
        .child(
            text(b.count())
                .key("json-tree-count")
                .role("status")
                .font(ty::CAPTION)
                .color(w.muted)
                .live_region(rune::LiveRegion::Polite),
        );
    let mut bar = row()
        .key("json-tree-search-bar")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(ui::input_edge(boxed, b.query.focused, t));
    for (key, label, glyph, step) in [
        (
            "json-tree-previous",
            "Previous match",
            &icons::CHEVRON_UP,
            Step::Previous,
        ),
        (
            "json-tree-next",
            "Next match",
            &icons::CHEVRON_DOWN,
            Step::Next,
        ),
    ] {
        bar = bar.child(
            ui::icon_button(
                key,
                glyph,
                label,
                move |s: &mut State, tx: &mut Tx| s.json.browse.step(step, tx),
                t,
            )
            .fill(w.card)
            .border(1.0, w.card_border)
            .disabled(b.matches.is_empty())
            .opacity(if b.matches.is_empty() { 0.45 } else { 1.0 }),
        );
    }
    bar
}

fn tree(s: &State, t: &Theme, overlays: &mut Vec<El>) -> El {
    let w = &t.w;
    // The kit draws the row's label for its size and tooltip; `coloured` draws what is seen.
    let clear = w.text.alpha(0.0);
    let mut style = TreeStyle::from_kit(&t.k)
        .label(ty::MONO, clear, clear)
        .chevron_colors(w.muted, w.muted)
        .hover(w.sel.alpha(0.5))
        .radius(4.0);
    style.row_height = ROW_HEIGHT;
    style.indent = 18.0;
    style.guides = false;
    style.selected = w.sel;
    let theme = t.clone();
    let built = Tree::new(
        |s: &State| &s.json.browse.model,
        |s: &mut State| &mut s.json.browse.model,
        |row: &Row| row.label.as_str(),
    )
    .name("JSON tree")
    .style(style)
    .row(|row, _| TreeItem::new(row.label.as_str()))
    .row_el(move |s, data, at, built| {
        let left = 6.0 + at.depth as f32 * 18.0 + 16.0 + 4.0;
        let mut built = built.child(
            row()
                .pin(Some(left), Some(0.0), Some(6.0), Some(0.0))
                .items_center()
                .a11y_hidden()
                .child(coloured(data, &s.json.browse, at.selected, &theme)),
        );
        if at.selected {
            built = built.child(
                el().pin(Some(0.0), Some(6.0), None, Some(6.0))
                    .w(3.0)
                    .radius(2.0)
                    .fill(theme.w.accent)
                    .a11y_hidden(),
            );
        }
        built
    })
    .on_toggle(|s: &mut State, id, open, _| {
        if open {
            s.json.browse.opened(id);
        }
    })
    .on_menu(|s: &mut State, id, point: PointerPress, _| {
        s.json.browse.model.select(id);
        s.json.browse.menu = id.parse().ok().map(|id| (id, point));
    })
    .scroll_bar(true)
    .build(s, &t.k)
    .grow(1.0)
    .min_h(0.0);
    if let Some((_, point)) = s.json.browse.menu {
        row_menu(point, t, overlays);
    }
    ui::field(t).padding(6.0).child(built)
}

/// What can be copied from the row that was pressed.
fn row_menu(point: PointerPress, t: &Theme, overlays: &mut Vec<El>) {
    Menu::new("json-tree-menu")
        .open(true)
        .at(point.x, point.y)
        .label("Copy")
        .item(
            MenuItem::new("Copy path")
                .key("json-tree-menu-path")
                .on_select_tx(|s: &mut State, tx: &mut Tx| {
                    s.json.browse.menu = None;
                    browse::copy_path(s, tx);
                }),
        )
        .item(
            MenuItem::new("Copy value")
                .key("json-tree-menu-value")
                .on_select_tx(|s: &mut State, tx: &mut Tx| {
                    s.json.browse.menu = None;
                    browse::copy_value(s, tx);
                }),
        )
        .focus_return(browse::TREE)
        .on_close(|s: &mut State| s.json.browse.menu = None)
        .build_overlay(&t.k, overlays);
}

/// A row's name and value in their colours, with what the search found marked.
fn coloured(data: &Row, b: &Browse, selected: bool, t: &Theme) -> El {
    let w = &t.w;
    // On the selected row's darker fill, the paler colours give way to stronger ones.
    let value = match data.kind {
        Kind::Object | Kind::Array if selected => w.muted,
        Kind::Object | Kind::Array => w.faint,
        Kind::String => w.json_string,
        _ if selected => w.text,
        _ => w.json_number,
    };
    let punctuation = if selected { w.muted } else { w.json_punct };
    let label = data.label.as_str();
    let colours = [
        (0..data.name, w.json_key),
        (data.name..data.name + 2, punctuation),
        (data.name + 2..label.len(), value),
    ];
    let query = b.query.text.to_lowercase();
    // The marks sit inside the name or the value, never across both.
    let mut marks = Vec::new();
    for (range, _) in [&colours[0], &colours[2]] {
        marks.extend(
            found(&label[range.clone()], &query)
                .into_iter()
                .map(|m| m.start + range.start..m.end + range.start),
        );
    }
    let mut spans = Vec::new();
    for (range, color) in colours {
        let mut at = range.start;
        for mark in marks.iter().filter(|m| range.contains(&m.start)) {
            if at < mark.start {
                spans.push(Span::new(at, mark.start).color(color));
            }
            spans.push(
                Span::new(mark.start, mark.end)
                    .color(w.text)
                    .bg(w.warn_bg, 1.0),
            );
            at = mark.end;
        }
        if at < range.end {
            spans.push(Span::new(at, range.end).color(color));
        }
    }
    rich(label, spans)
        .font(ty::MONO)
        .color(w.text)
        .grow(1.0)
        .min_w(0.0)
        .truncate()
}

/// Where `text` holds `query`, which is lower case, ignoring letter case.
fn found(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    if query.is_empty() {
        return out;
    }
    let mut at = 0;
    while at < text.len() {
        let mut rest = query;
        let mut end = at;
        for c in text[at..].chars() {
            let lower: String = c.to_lowercase().collect();
            let Some(left) = rest.strip_prefix(lower.as_str()) else {
                break;
            };
            rest = left;
            end += c.len_utf8();
            if rest.is_empty() {
                break;
            }
        }
        if rest.is_empty() {
            out.push(at..end);
            at = end;
        } else {
            at += text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// The selected row's path, and what can be copied.
fn selection_bar(j: &Json, t: &Theme) -> El {
    let b = &j.browse;
    let path = match (b.index(), b.selected()) {
        (Some(index), Some(id)) => Some(index.path(id)),
        _ => None,
    };
    let has = path.is_some();
    let line = match path {
        Some(path) => text(path.clone())
            .font(ty::MONO)
            .color(t.w.text)
            .help_when_truncated(path),
        None => text(if b.index().is_some() {
            "Select a row to see its path"
        } else {
            ""
        })
        .font(ty::CAPTION)
        .color(t.w.faint),
    };
    let copy = |key: &'static str, idle: &'static str| {
        if j.copied.is(key) { "Copied" } else { idle }
    };
    row()
        .key("json-tree-selection")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            line.key("json-tree-path")
                .truncate()
                .grow(1.0)
                .min_w(0.0)
                .live_region(rune::LiveRegion::Polite),
        )
        .child(ui::button(
            "json-tree-copy-path",
            copy("json-tree-copy-path", "Copy path"),
            has,
            browse::copy_path,
            t,
        ))
        .child(ui::button(
            "json-tree-copy-value",
            copy("json-tree-copy-value", "Copy value"),
            has,
            browse::copy_value,
            t,
        ))
}
