//! Controls the step 4 tools share: highlighted JSON, warning and error banners, the dashed drop
//! area and the card that keeps private material hidden until revealed.

use rune::rune_json::Value;
use rune::tok::TextStyle;
use rune::{El, Icon, LiveRegion, Span, col, el, icon, row, text};

use crate::State;
use crate::theme::{Theme, icons, ty};
use crate::ui;

// JSON.

/// A note beside one top-level member of a JSON object, as the JWT payload shows for times.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    /// Bold, in the error colour.
    Bad,
}

/// One line of formatted JSON: its text, the coloured ranges, and the top-level key it starts,
/// if any.
#[derive(Clone, Debug, PartialEq)]
pub struct JsonLine {
    pub text: String,
    pub spans: Vec<(std::ops::Range<usize>, Syntax)>,
    pub member: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Key,
    String,
    Number,
    Literal,
}

/// `value` laid out two spaces per level, keys in their original order.
pub fn json_lines(value: &Value) -> Vec<JsonLine> {
    let mut lines = Vec::new();
    let mut first = JsonLine {
        text: String::new(),
        spans: Vec::new(),
        member: None,
    };
    write_value(value, 0, true, &mut first, &mut lines);
    lines.push(first);
    lines
}

fn write_value(
    value: &Value,
    depth: usize,
    last: bool,
    line: &mut JsonLine,
    lines: &mut Vec<JsonLine>,
) {
    let comma = if last { "" } else { "," };
    let indent = |d: usize| "  ".repeat(d);
    match value {
        Value::Object(members) if !members.is_empty() => {
            line.text.push('{');
            for (i, (key, member)) in members.iter().enumerate() {
                lines.push(std::mem::replace(line, new_line(depth == 0, key)));
                line.text.push_str(&indent(depth + 1));
                let quoted = Value::String(key.clone()).to_string();
                push(line, &quoted, Some(Syntax::Key));
                line.text.push_str(": ");
                write_value(member, depth + 1, i + 1 == members.len(), line, lines);
            }
            lines.push(std::mem::replace(line, new_line(false, "")));
            line.text.push_str(&indent(depth));
            line.text.push('}');
            line.text.push_str(comma);
        }
        Value::Array(items) if !items.is_empty() => {
            line.text.push('[');
            for (i, item) in items.iter().enumerate() {
                lines.push(std::mem::replace(line, new_line(false, "")));
                line.text.push_str(&indent(depth + 1));
                write_value(item, depth + 1, i + 1 == items.len(), line, lines);
            }
            lines.push(std::mem::replace(line, new_line(false, "")));
            line.text.push_str(&indent(depth));
            line.text.push(']');
            line.text.push_str(comma);
        }
        scalar => {
            let syntax = match scalar {
                Value::String(_) => Some(Syntax::String),
                Value::Int(_) | Value::Uint(_) | Value::Float(_) => Some(Syntax::Number),
                Value::Bool(_) | Value::Null => Some(Syntax::Literal),
                _ => None,
            };
            push(line, &scalar.to_string(), syntax);
            line.text.push_str(comma);
        }
    }
}

fn new_line(top_level: bool, key: &str) -> JsonLine {
    JsonLine {
        text: String::new(),
        spans: Vec::new(),
        member: top_level.then(|| key.to_owned()),
    }
}

fn push(line: &mut JsonLine, s: &str, syntax: Option<Syntax>) {
    let start = line.text.len();
    line.text.push_str(s);
    if let Some(syntax) = syntax {
        line.spans.push((start..line.text.len(), syntax));
    }
}

/// Highlighted JSON. `note` gives the text beside a top-level member; with any notes the view has
/// a second column for them.
pub fn json_view(key: &str, value: &Value, note: impl Fn(&str) -> Option<Note>, t: &Theme) -> El {
    let w = &t.w;
    let lines = json_lines(value);
    let notes: Vec<Option<Note>> = lines
        .iter()
        .map(|l| l.member.as_deref().and_then(&note))
        .collect();
    let any_note = notes.iter().any(Option::is_some);
    let mut view = col().key(key.to_owned()).w_full().min_w(0.0);
    for (i, (line, note)) in lines.into_iter().zip(notes).enumerate() {
        let spans: Vec<Span> = line
            .spans
            .iter()
            .map(|(range, syntax)| {
                Span::new(range.start, range.end).color(match syntax {
                    Syntax::Key => w.json_key,
                    Syntax::String => w.json_string,
                    Syntax::Number => w.json_number,
                    Syntax::Literal => w.json_number,
                })
            })
            .collect();
        let code = text(line.text)
            .font(ty::MONO.lh(21.0))
            .color(w.json_punct)
            .spans(spans)
            .grow(1.0)
            .min_w(0.0)
            // A long value wraps rather than being cut, even in the smallest window at 200%.
            .wrap_anywhere();
        let mut r = row()
            .key(format!("{key}-line-{i}"))
            .w_full()
            .gap(12.0)
            .child(code);
        if any_note && let Some(note) = note {
            let (font, color) = match note.tone {
                Tone::Quiet => (ty::CAPTION.lh(21.0), w.faint),
                Tone::Bad => (TextStyle::new(12.0, 600.0).lh(21.0), w.bad),
            };
            r = r.child(
                text(note.text)
                    .key(format!("{key}-note-{i}"))
                    .font(font)
                    .color(color),
            );
        }
        view = view.child(r);
    }
    view
}

// Banners.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerKind {
    Warning,
    Error,
}

/// A strip above a tool's results: an icon, a bold title, a sentence and an optional action.
pub fn banner(
    key: &str,
    kind: BannerKind,
    glyph: &'static Icon,
    title: &str,
    message: &str,
    action: Option<El>,
    t: &Theme,
) -> El {
    let w = &t.w;
    let (fill, border, tint, region) = match kind {
        BannerKind::Warning => (w.warn_bg, w.warn_border, w.warn_icon, LiveRegion::Polite),
        BannerKind::Error => (w.bad_bg, w.bad_bg, w.bad, LiveRegion::Assertive),
    };
    let mut strip = row()
        .key(key.to_owned())
        .role(if kind == BannerKind::Error {
            "alert"
        } else {
            "status"
        })
        .live_region(region)
        .w_full()
        .min_h(44.0)
        .items_center()
        .gap(12.0)
        .px(14.0)
        .py(8.0)
        .radius(6.0)
        .fill(fill)
        .border(1.0, border)
        .child(icon(glyph, 16.0).color(tint))
        .child(text(title.to_owned()).font(ty::BODY_STRONG).color(w.text))
        .child(
            text(message.to_owned())
                .font(ty::BODY)
                .color(w.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        );
    if let Some(action) = action {
        strip = strip.child(action);
    }
    strip
}

// Drop area.

/// The dashed target for dropping a file, with a title, a hint and actions. The caller handles
/// the drop on an element around it, and passes `hover` while a file is over it.
pub fn drop_area(
    key: &str,
    title: &str,
    hint: &str,
    actions: Vec<El>,
    hover: bool,
    t: &Theme,
) -> El {
    let w = &t.w;
    let (border, width) = if hover {
        (w.accent, 2.0)
    } else {
        (w.field_border, 1.0)
    };
    col()
        .key(key.to_owned())
        .role("region")
        .label(title.to_owned())
        .w_full()
        .items_center()
        .gap(8.0)
        .padding(24.0)
        .radius(8.0)
        .fill(w.field)
        .border(width, border)
        .border_dash(6.0, 4.0)
        .child(icon(&icons::FILE, 24.0).color(w.muted))
        .child(text(title.to_owned()).font(ty::NAV).color(w.text))
        .child(
            text(hint.to_owned())
                .font(ty::CAPTION)
                .color(w.faint)
                .wrap(),
        )
        .child(row().gap(8.0).pt(4.0).children(actions))
}

// Secret card.

/// What a [`secret_card`] shows and does.
pub struct SecretCard<'a> {
    pub key: &'a str,
    pub heading: &'a str,
    /// The words after the heading, such as "Hidden".
    pub status: &'a str,
    /// The text, only while revealed. While hidden nothing of it reaches the element tree.
    pub revealed: Option<&'a str>,
    /// Whether Copy shows Copied.
    pub copied: bool,
    pub on_toggle: fn(&mut State, &mut rune::Tx),
    pub on_copy: fn(&mut State, &mut rune::Tx),
    pub on_save: fn(&mut State, &mut rune::Tx),
}

/// The placeholder shown while hidden: always the same length, whatever is hidden.
pub const HIDDEN_DOTS: &str = "••••••••••••••••••••••••••••••••••••••••";

pub fn secret_card(c: SecretCard<'_>, t: &Theme) -> El {
    let w = &t.w;
    let key = c.key;
    let header = row()
        .w_full()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .child(ui::heading(c.heading, t))
        .child(
            text(c.status.to_owned())
                .key(format!("{key}-status"))
                .font(ty::CAPTION)
                .color(w.faint)
                .grow(1.0)
                .min_w(0.0),
        )
        .children({
            // Each button says what it acts on, such as "Copy private key".
            let item = c.heading.to_lowercase();
            let reveal = if c.revealed.is_some() {
                "Hide"
            } else {
                "Reveal"
            };
            let copy = if c.copied { "Copied" } else { "Copy" };
            [
                (format!("{key}-reveal"), reveal, c.on_toggle),
                (format!("{key}-copy"), copy, c.on_copy),
                (format!("{key}-save"), "Save…", c.on_save),
            ]
            .map(|(k, visible, on_press)| {
                ui::acting_on(ui::button(k, visible, true, on_press, t), visible, &item)
            })
        });
    let body = match c.revealed {
        Some(secret) => col()
            .key(format!("{key}-text"))
            .w_full()
            .padding(12.0)
            .radius(4.0)
            .fill(w.field)
            .border(1.0, w.field_border)
            .child(
                text(secret.to_owned())
                    .font(ty::MONO)
                    .color(w.text)
                    .wrap_anywhere()
                    .selectable(true),
            ),
        None => el()
            .key(format!("{key}-hidden"))
            .role("img")
            .label(format!("{}, hidden", c.heading))
            .w_full()
            .h(38.0)
            .px(12.0)
            .center_y()
            .radius(4.0)
            .fill(w.field)
            .border(1.0, w.field_border)
            .child(
                text(HIDDEN_DOTS)
                    .font(TextStyle::new(14.0, 400.0).mono().tracking(2.0))
                    .color(w.faint),
            ),
    };
    ui::card(t)
        .key(key.to_owned())
        .role("region")
        .label(c.heading.to_owned())
        .w_full()
        .gap(10.0)
        .px(16.0)
        .py(14.0)
        .child(header)
        .child(body)
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime};

    use super::*;

    fn parse(s: &str) -> Value {
        rune::rune_json::parse(s).unwrap().root().to_value()
    }

    #[test]
    fn json_keeps_key_order_and_indents_two_spaces() {
        let value = parse(r#"{"z":1,"a":{"b":[true,null]},"m":"x"}"#);
        let text: Vec<String> = json_lines(&value).into_iter().map(|l| l.text).collect();
        assert_eq!(
            text,
            [
                "{",
                "  \"z\": 1,",
                "  \"a\": {",
                "    \"b\": [",
                "      true,",
                "      null",
                "    ]",
                "  },",
                "  \"m\": \"x\"",
                "}",
            ]
        );
        let members: Vec<Option<String>> =
            json_lines(&value).into_iter().map(|l| l.member).collect();
        assert_eq!(members[1].as_deref(), Some("z"));
        assert_eq!(members[2].as_deref(), Some("a"));
        assert_eq!(members[3], None, "only top-level members carry notes");
    }

    #[test]
    fn json_colours_keys_strings_and_numbers() {
        let lines = json_lines(&parse(r#"{"exp":1797499800,"s":"a\"b"}"#));
        assert_eq!(
            lines[1].spans,
            vec![(2..7, Syntax::Key), (9..19, Syntax::Number)]
        );
        assert_eq!(lines[2].text, "  \"s\": \"a\\\"b\"");
        assert_eq!(lines[2].spans[1].1, Syntax::String);
    }

    #[test]
    fn empty_containers_stay_on_one_line() {
        let text: Vec<String> = json_lines(&parse(r#"{"a":{},"b":[]}"#))
            .into_iter()
            .map(|l| l.text)
            .collect();
        assert_eq!(text, ["{", "  \"a\": {},", "  \"b\": []", "}"]);
    }

    const SECRET: &str = "-----BEGIN PRIVATE KEY-----MIIEvQIBADANBgkqhkiG9w0BAQEFAASC";

    fn nothing(_: &mut State, _: &mut rune::Tx) {}

    fn card(revealed: bool) -> El {
        let t = Theme::new(false);
        secret_card(
            SecretCard {
                key: "private",
                heading: "Private key",
                status: if revealed { "Shown" } else { "Hidden" },
                revealed: revealed.then_some(SECRET),
                copied: false,
                on_toggle: nothing,
                on_copy: nothing,
                on_save: nothing,
            },
            &t,
        )
    }

    fn card_view(revealed: bool) -> Runtime<State> {
        fn hidden(_: &State, _: &mut Cx<State>) -> El {
            card(false)
        }
        fn shown(_: &State, _: &mut Cx<State>) -> El {
            card(true)
        }
        let view = if revealed { shown } else { hidden };
        let mut rt = Runtime::new(State::default(), view, (800.0, 400.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_hidden_secret_card_has_none_of_its_text_in_the_tree() {
        let rt = card_view(false);
        let tree = rt.accessibility_json().to_string();
        assert!(tree.contains("Private key, hidden"));
        assert!(!tree.contains("BEGIN PRIVATE KEY") && !tree.contains("MIIE"));
        assert!(rt.find("private-reveal").is_some());

        let rt = card_view(true);
        let tree = rt.accessibility_json().to_string();
        assert!(
            tree.contains("MIIEvQIBADANBgkqhkiG9w0BAQEFAASC"),
            "shown once revealed"
        );
    }
}
