//! Building blocks every tool page shares: cards with a heading and actions, the sunken field,
//! status and error lines, the input and output pair, switches, single-line inputs, result rows
//! with Copy, and the two-second "Copied" state.

use std::time::Duration;

use rune::{El, LiveRegion, TextEdit, Tx, col, el, icon, row, text, text_input};
use rune_kit::syntax::{Syntax, SyntaxTheme};
use rune_kit::{
    CodeEditor, CodeView, ControlSize, Select, SelectAppearance, SelectOption, SelectState,
};

use crate::State;
use crate::theme::{Theme, icons, ty};
use crate::ui;

/// How long a Copy button says Copied.
pub const COPIED_FOR: f64 = 2.0;
/// Below this content width, side-by-side cards stack.
pub const STACK_BELOW: f32 = 720.0;
/// Each card's height when stacked.
pub const STACKED_CARD_HEIGHT: f32 = 300.0;

/// Which Copy button on a page says Copied, and until when (window clock seconds).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Copied(Option<(String, f64)>);

impl Copied {
    pub fn is(&self, key: &str) -> bool {
        self.0.as_ref().is_some_and(|(k, _)| k == key)
    }

    pub fn set(&mut self, key: impl Into<String>, until: f64) {
        self.0 = Some((key.into(), until));
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// Ends the Copied state once its time is up. Returns whether anything changed.
    pub fn poll(&mut self, clock: f64) -> bool {
        if self.0.as_ref().is_some_and(|(_, until)| clock >= *until) {
            self.0 = None;
            return true;
        }
        false
    }
}

/// Marks `key` as copied in the page's [`Copied`] and tells screen readers `said`.
fn mark_copied(
    s: &mut State,
    tx: &mut Tx,
    slot: fn(&mut State) -> &mut Copied,
    key: &str,
    said: String,
) {
    slot(s).set(key, tx.clock() + COPIED_FOR);
    tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
    tx.announce(said, LiveRegion::Polite);
}

/// Copies ordinary text (not a secret) and marks the button `key` as Copied.
pub fn copy_text(
    tx: &mut Tx,
    text: impl Into<String>,
    key: impl Into<String>,
    slot: fn(&mut State) -> &mut Copied,
) {
    let key = key.into();
    tx.copy_then(text.into(), move |s: &mut State, result, tx: &mut Tx| {
        if result.is_ok() {
            mark_copied(s, tx, slot, &key, "Copied".into());
        }
    });
}

/// Copies a secret with the expiring copy from Settings and marks the button `key` as Copied.
pub fn copy_secret_text(
    s: &mut State,
    tx: &mut Tx,
    text: impl Into<String>,
    key: &str,
    slot: fn(&mut State) -> &mut Copied,
) {
    let setting = s.clear_secrets_after;
    crate::secrets::copy_secret(tx, text, setting);
    mark_copied(s, tx, slot, key, format!("Copied. {}", setting.sentence()));
}

/// A Copy button that reads Copied, with a check, while `copied`.
pub fn copy_button<M>(
    key: impl Into<String>,
    copied: bool,
    enabled: bool,
    on_press: impl rune::IntoPressHandler<M>,
    t: &Theme,
) -> El {
    let key = key.into();
    let label = if copied { "Copied" } else { "Copy" };
    ui::button(key, label, enabled, on_press, t)
}

/// Names a button after what it acts on, such as "Copy SHA-256" for a button that reads Copy, so
/// screen readers can tell same-looking buttons apart. The name starts with the visible text, as
/// WCAG 2.5.3 asks, so speech users can still say what they see.
pub fn acting_on(button: El, visible: &str, item: &str) -> El {
    button.label(format!("{visible} {item}"))
}

/// A [`copy_button`] for one of several values on a page, named after the value it copies.
pub fn copy_button_for<M>(
    key: impl Into<String>,
    item: &str,
    copied: bool,
    enabled: bool,
    on_press: impl rune::IntoPressHandler<M>,
    t: &Theme,
) -> El {
    let visible = if copied { "Copied" } else { "Copy" };
    acting_on(
        copy_button(key, copied, enabled, on_press, t),
        visible,
        item,
    )
}

/// The primary Copy button of an output card.
pub fn primary_copy_button<M>(
    key: impl Into<String>,
    copied: bool,
    enabled: bool,
    on_press: impl rune::IntoPressHandler<M>,
    t: &Theme,
) -> El {
    ui::primary_button(
        key,
        if copied { "Copied" } else { "Copy" },
        Some(if copied { &icons::CHECK } else { &icons::COPY }),
        enabled,
        on_press,
        t,
    )
}

/// A card for one part of a page: a region with the card padding.
pub fn tool_card(key: impl Into<String>, label: &str, t: &Theme) -> El {
    ui::card(t)
        .key(key.into())
        .role("region")
        .label(label.to_owned())
        .min_w(0.0)
        .gap(10.0)
        .px(16.0)
        .py(14.0)
}

/// A card's heading row: the heading, then its actions at the end.
pub fn card_header(heading: &str, actions: Vec<El>, t: &Theme) -> El {
    row()
        .w_full()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .child(ui::heading(heading, t).grow(1.0).min_w(0.0))
        .children(actions)
}

/// The sunken box that holds text, a file or a preview. It fills the card's height.
pub fn field(t: &Theme) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.w.field)
        .border(1.0, t.w.field_border)
        .radius(4.0)
        .clip_rounded(4.0)
}

/// A text box's edge (WCAG 1.4.11): the faint outline darkens to a `field_bottom` line along
/// the bottom, as Windows 11 draws text boxes, and the 2-point accent line replaces it on focus.
pub fn input_edge(boxed: El, focused: bool, t: &Theme) -> El {
    if focused {
        boxed.border_sides([1.0, 1.0, 2.0, 1.0], t.w.accent)
    } else {
        boxed.border_gradient(1.0, t.w.field_border, t.w.field_bottom)
    }
}

/// [`field`] sized to its content rather than filling the card.
pub fn field_box(t: &Theme) -> El {
    col()
        .w_full()
        .fill(t.w.field)
        .border(1.0, t.w.field_border)
        .radius(4.0)
}

/// A caption under a card: counts and descriptions, announced politely.
pub fn status(key: impl Into<String>, line: String, t: &Theme) -> El {
    text(line)
        .key(key.into())
        .font(ty::CAPTION)
        .color(t.w.faint)
        .wrap()
        .live_region(LiveRegion::Polite)
}

/// A short note in the text colour, announced politely: a refused file, an empty clipboard.
pub fn note_line(key: impl Into<String>, line: &str, t: &Theme) -> El {
    text(line.to_owned())
        .key(key.into())
        .font(ty::CAPTION)
        .color(t.w.text)
        .wrap()
        .live_region(LiveRegion::Polite)
}

/// A muted hint centred in a field, for empty and working states.
pub fn hint_box(key: impl Into<String>, hint: &str, t: &Theme) -> El {
    field(t).center().padding(16.0).child(
        text(hint.to_owned())
            .key(key.into())
            .font(ty::BODY)
            .color(t.w.muted)
            .wrap(),
    )
}

/// The error strip beside an input: an icon and the reason in plain words, announced at once.
pub fn error_line(key: impl Into<String>, message: &str, action: Option<El>, t: &Theme) -> El {
    let w = &t.w;
    let mut r = row()
        .key(key.into())
        .role("alert")
        .w_full()
        .items_center()
        .gap(8.0)
        .px(12.0)
        .py(8.0)
        .radius(4.0)
        .fill(w.bad_bg)
        .live_region(LiveRegion::Assertive)
        .child(icon(&icons::ERROR, 16.0).color(w.bad))
        .child(
            text(message.to_owned())
                .font(ty::BODY)
                .color(w.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        );
    if let Some(action) = action {
        r = r.child(action);
    }
    r
}

/// A quiet information line with an icon, such as a note about what a conversion dropped.
pub fn info_line(key: impl Into<String>, message: &str, t: &Theme) -> El {
    let w = &t.w;
    row()
        .key(key.into())
        .role("status")
        .w_full()
        .gap(8.0)
        .items_center()
        .live_region(LiveRegion::Polite)
        .child(icon(&icons::INFO, 14.0).color(w.warn_icon))
        .child(
            text(message.to_owned())
                .font(ty::CAPTION)
                .color(w.muted)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

/// Two cards side by side, filling the page's height, or stacked when the page is narrow.
pub fn code_pair(key: &str, input: El, output: El, stacked: bool) -> El {
    if stacked {
        col()
            .key(key.to_owned())
            .w_full()
            .gap(14.0)
            .child(input.h(STACKED_CARD_HEIGHT))
            .child(output.h(STACKED_CARD_HEIGHT))
    } else {
        row()
            .key(key.to_owned())
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(14.0)
            .child(input.grow(1.0).w(0.0).h_full())
            .child(output.grow(1.0).w(0.0).h_full())
    }
}

/// What a [`code_input`] edits and how.
pub struct CodeInput<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub placeholder: &'a str,
    pub edit: &'a TextEdit,
    pub on_edit: fn(&mut State) -> &mut TextEdit,
    pub on_change: fn(&mut State, &mut Tx),
    /// A highlighting language such as `json` or `yaml`.
    pub language: Option<&'static str>,
    pub wrap: bool,
}

/// The syntax colours the app uses for JSON and YAML.
pub fn syntax_theme(language: Option<&str>, t: &Theme) -> SyntaxTheme {
    let w = &t.w;
    let theme = SyntaxTheme::from_kit(&t.k)
        .with(Syntax::Property, w.json_key)
        .with(Syntax::String, w.json_string)
        .with(Syntax::Number, w.json_number)
        .with(Syntax::Punctuation, w.json_punct);
    if !matches!(language, Some("sql" | "xml")) {
        return theme;
    }
    // SQL and XML use the same colours: keywords and tag names as keys, attribute names as
    // numbers, and names in SQL as text.
    theme
        .with(Syntax::Keyword, w.json_key)
        .with(Syntax::Attribute, w.json_number)
        .with(Syntax::Operator, w.json_punct)
        .with(Syntax::Comment, w.faint)
        .with(Syntax::Type, w.json_key)
        .with(Syntax::Function, w.text)
        .with(Syntax::Variable, w.text)
}

/// A monospace editor in a field, with the accent line along its bottom while focused.
pub fn code_input(
    c: CodeInput<'_>,
    extras: impl FnOnce(CodeEditor) -> CodeEditor,
    t: &Theme,
) -> El {
    let on_edit = c.on_edit;
    let on_change = c.on_change;
    let mut editor = CodeEditor::new(c.edit)
        .key(c.key.to_owned())
        .label(c.label.to_owned())
        .placeholder(c.placeholder.to_owned())
        .line_numbers(false)
        .highlight_active_line(false)
        .highlight_matching_brackets(false)
        // Tab and Shift+Tab move focus on, as in any Windows text box, so the keyboard is never
        // trapped in an input (WCAG 2.1.2). Pasted tabs are kept.
        .indent_with_tab(false)
        // Tabbing in scrolls the caret into view, even in a box taller than the window.
        .reveal_caret_on_focus(true)
        .plain()
        .padding(12.0, 10.0)
        .style(ty::MONO)
        .syntax_theme(syntax_theme(c.language, t));
    editor = if c.wrap {
        editor.wrap_anywhere(true)
    } else {
        editor.wrap(false)
    };
    if let Some(language) = c.language {
        editor = editor.language(language);
    }
    let editor = extras(editor)
        .on_edit(move |s: &mut State| on_edit(s))
        .on_change(move |s: &mut State, tx: &mut Tx| on_change(s, tx))
        .build(&t.k)
        .w_full()
        .h_full();
    input_edge(field(t).child(editor), c.edit.focused, t)
}

/// Read-only monospace text in a field, highlighted as `language` when given.
pub fn code_output(key: &str, label: &str, body: &str, language: Option<&str>, t: &Theme) -> El {
    let mut view = CodeView::new(body)
        .key(key.to_owned())
        .label(label.to_owned())
        .line_numbers(false)
        .wrap_anywhere(true)
        .plain()
        .padding(12.0, 10.0)
        .style(ty::MONO)
        .syntax_theme(syntax_theme(language, t));
    if let Some(language) = language {
        view = view.language(language.to_owned());
    }
    field(t).child(view.build(&t.k).w_full().h_full())
}

/// The app's look for a kit table with rows `row_height` tall.
pub fn table_style(row_height: f32, t: &Theme) -> rune_kit::TableStyle {
    let w = &t.w;
    rune_kit::TableStyle {
        row_height,
        header_height: 30.0,
        cell_pad: 10.0,
        font: ty::BODY,
        mono: ty::MONO,
        header_font: ty::CAPTION,
        text: w.text,
        muted: w.muted,
        header_text: w.muted,
        rule: w.card_border,
        selected: w.accent_soft,
        ..rune_kit::TableStyle::from_kit(&t.k)
    }
}

/// A caption above a control.
pub fn labelled(caption: &str, control: El, t: &Theme) -> El {
    col()
        .gap(6.0)
        .child(text(caption.to_owned()).font(ty::CAPTION).color(t.w.muted))
        .child(control)
}

/// An on/off switch with its label after it, drawn in the app's own style.
pub fn switch(
    key: &str,
    label: &str,
    on: bool,
    on_toggle: fn(&mut State, &mut Tx),
    t: &Theme,
) -> El {
    let w = &t.w;
    let (track, border, knob_x, knob) = if on {
        (w.accent, w.accent, 18.0, w.on_accent)
    } else {
        (w.field, w.muted, 4.0, w.muted)
    };
    let control = el()
        .w(40.0)
        .h(20.0)
        .radius(10.0)
        .fill(track)
        .border(1.0, border)
        .child(
            el().absolute(knob_x, 4.0)
                .w(12.0)
                .h(12.0)
                .radius(6.0)
                .fill(knob),
        );
    row()
        .key(key.to_owned())
        .role("switch")
        .label(label.to_owned())
        .checked(on)
        .h(32.0)
        .gap(8.0)
        .px(4.0)
        .items_center()
        .radius(4.0)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.0, w.accent)
        .on_press(move |s: &mut State, tx: &mut Tx| on_toggle(s, tx))
        .child(control)
        .child(text(label.to_owned()).font(ty::BODY).color(w.text))
}

/// What a [`line_input`] edits.
pub struct LineInput<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub placeholder: &'a str,
    pub edit: &'a TextEdit,
    pub on_edit: fn(&mut State) -> &mut TextEdit,
    pub on_change: fn(&mut State, &mut Tx),
    pub mono: bool,
    /// Draws the error outline.
    pub invalid: bool,
}

/// A 32-point single-line text box in the field style.
pub fn line_input(c: LineInput<'_>, t: &Theme) -> El {
    let w = &t.w;
    let on_edit = c.on_edit;
    let on_change = c.on_change;
    let style = if c.mono { ty::MONO } else { ty::BODY };
    let mut input = text_input(c.edit, style)
        .key(c.key.to_owned())
        .single_line()
        .label(c.label.to_owned())
        .placeholder(c.placeholder.to_owned(), w.faint)
        .color(w.text)
        .grow(1.0)
        .min_w(0.0)
        // Fills the box's height, so a click anywhere in the box reaches the input (at least
        // 24 points tall, WCAG 2.5.8).
        .py(5.0)
        .on_edit(move |s: &mut State| on_edit(s))
        .on_input_change(move |s: &mut State, tx: &mut Tx| on_change(s, tx));
    if c.edit.is_secure() {
        input = input.secure();
    }
    let boxed = row()
        .h(32.0)
        .min_h(32.0)
        .max_h(32.0)
        .px(10.0)
        .items_center()
        .grow(1.0)
        .min_w(0.0)
        .fill(w.field)
        .border(1.0, if c.invalid { w.bad } else { w.field_border })
        .radius(4.0)
        .child(input);
    // A bad value keeps its `bad` outline until the box takes focus.
    if c.invalid && !c.edit.focused {
        boxed
    } else {
        input_edge(boxed, c.edit.focused, t)
    }
}

/// One result: a label, the value in monospace, an optional badge and note.
pub struct ResultRow<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub value: &'a str,
    /// A short marker after the value, such as "Matches".
    pub badge: Option<&'a str>,
    /// A muted note under the value.
    pub note: Option<&'a str>,
    /// Shows the value muted, as for "None".
    pub muted: bool,
}

impl<'a> ResultRow<'a> {
    pub fn new(key: &'a str, label: &'a str, value: &'a str) -> ResultRow<'a> {
        ResultRow {
            key,
            label,
            value,
            badge: None,
            note: None,
            muted: false,
        }
    }
}

/// A [`ResultRow`] with its buttons at the end (usually Copy). `last` leaves off the dividing
/// line.
pub fn result_row(r: ResultRow<'_>, actions: Vec<El>, last: bool, t: &Theme) -> El {
    let w = &t.w;
    let mut value = row().w_full().min_w(0.0).gap(8.0).items_center().child(
        text(r.value.to_owned())
            .key(format!("{}-value", r.key))
            .font(if r.muted { ty::BODY } else { ty::MONO })
            .color(if r.muted { w.faint } else { w.text })
            .wrap_anywhere()
            .selectable(!r.muted)
            .min_w(0.0),
    );
    if let Some(badge) = r.badge {
        value = value.child(
            text(badge.to_owned())
                .key(format!("{}-badge", r.key))
                .font(ty::CAPTION)
                .color(w.ok)
                .px(8.0)
                .py(2.0)
                .radius(4.0)
                .fill(w.ok_bg),
        );
    }
    let mut body = col().grow(1.0).min_w(0.0).gap(2.0).child(value);
    if let Some(note) = r.note {
        body = body.child(
            text(note.to_owned())
                .font(ty::CAPTION)
                .color(w.faint)
                .wrap(),
        );
    }
    let mut line = row()
        .key(r.key.to_owned())
        .role("group")
        .label(r.label.to_owned())
        .w_full()
        .min_h(40.0)
        .py(4.0)
        .gap(12.0)
        .items_center()
        .child(
            text(r.label.to_owned())
                .font(ty::BODY)
                .color(w.muted)
                .w(130.0),
        )
        .child(body)
        .children(actions);
    if !last {
        line = line.border_sides([0.0, 0.0, 1.0, 0.0], w.card_border);
    }
    line
}

/// Rows from [`result_row`] in a sunken list.
pub fn result_rows(key: &str, label: &str, rows: Vec<El>, t: &Theme) -> El {
    field_box(t)
        .key(key.to_owned())
        .role("list")
        .label(label.to_owned())
        .px(12.0)
        .py(4.0)
        .children(rows)
}

/// A labelled single-line field with Copy at the end and its error under it, for pages whose
/// fields update each other (Number base, Date and timestamp).
pub fn linked_field(caption: &str, input: El, copy: El, error: Option<El>, t: &Theme) -> El {
    let mut c = col()
        .w_full()
        .gap(6.0)
        .child(text(caption.to_owned()).font(ty::CAPTION).color(t.w.muted));
    c = c.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(input)
            .child(copy),
    );
    if let Some(error) = error {
        c = c.child(error);
    }
    c
}

/// Paste for a text input: reads the clipboard's text and hands it to `on_text`, or says the
/// clipboard has no text through `on_empty`.
pub fn paste_text(tx: &mut Tx, on_text: fn(&mut State, &str), on_empty: fn(&mut State, &str)) {
    tx.read_clipboard(
        move |s: &mut State, content: &rune::ClipboardContent, tx: &mut Tx| {
            let text = content.text();
            if text.is_empty() {
                const EMPTY: &str = "There is no text on the clipboard to paste.";
                on_empty(s, EMPTY);
                tx.announce(EMPTY, LiveRegion::Polite);
            } else {
                on_text(s, text);
            }
        },
    );
}

/// "1 character" or "671 characters", for status lines.
pub fn characters(text: &str) -> String {
    let count = text.chars().count();
    match count {
        1 => "1 character".into(),
        n => format!("{} characters", thousands(n as u64)),
    }
}

/// A whole number with commas between thousands: 1,662.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Save as file for a text output: asks where, writes `text` there as UTF-8, and reports the
/// outcome through `note`.
pub fn save_text(
    tx: &mut Tx,
    name: &str,
    extension: &str,
    text: String,
    note: fn(&mut State) -> &mut Option<String>,
) {
    let options = rune::FileDialogOptions {
        title: "Save output".into(),
        file_name: Some(name.to_owned()),
        add_to_recent: false,
        ..Default::default()
    }
    .filter(format!("{} file", extension.to_uppercase()), &[extension])
    .filter("All files", &["*"]);
    tx.save_file(options, move |s: &mut State, result, tx: &mut Tx| {
        let message = match result {
            Ok(Some(path)) => {
                let file = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                match std::fs::write(&path, text.as_bytes()) {
                    Ok(()) => format!("Saved as {file}."),
                    Err(_) => format!("Could not save {file}. Check the folder can be written to."),
                }
            }
            Ok(None) => return,
            Err(_) => "The save dialog could not be opened.".into(),
        };
        tx.announce(message.clone(), LiveRegion::Polite);
        *note(s) = Some(message);
    });
}

/// "3 bytes", "4.1 KB", "2.3 MB", "2.0 GB".
pub fn file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    match bytes {
        1 => "1 byte".into(),
        0..1024 => format!("{bytes} bytes"),
        _ if b < KB * KB => format!("{:.1} KB", b / KB),
        _ if b < KB * KB * KB => format!("{:.1} MB", b / (KB * KB)),
        _ => format!("{:.1} GB", b / (KB * KB * KB)),
    }
}

/// A thin bar filled to `share` (0 to 1), labelled for screen readers with the percentage.
pub fn progress_bar(key: &str, label: &str, share: f64, t: &Theme) -> El {
    let w = &t.w;
    let percent = (share * 100.0).floor() as u32;
    el().key(key.to_owned())
        .role("progressbar")
        .label(format!("{label}: {percent}%"))
        .w_full()
        .h(6.0)
        .radius(3.0)
        .fill(w.field_border)
        .clip_rounded(3.0)
        .child(
            el().h_full()
                .w_frac(share.clamp(0.0, 1.0) as f32)
                .radius(3.0)
                .fill(w.accent),
        )
}

/// What a [`choice`] offers.
pub struct Choice<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub options: &'a [&'static str],
    pub selected: usize,
    pub width: f32,
    pub picker: &'a SelectState,
    pub on_picker: fn(&mut State) -> &mut SelectState,
    pub on_pick: fn(&mut State, usize),
}

/// A drop-down list with its caption above it, 32 points tall, for choices with too many options
/// for [`segmented`](super::segmented).
pub fn choice(c: Choice<'_>, t: &Theme, overlays: &mut Vec<El>) -> El {
    let options: Vec<SelectOption> = c
        .options
        .iter()
        .enumerate()
        .map(|(i, label)| SelectOption::new(i.to_string(), *label))
        .collect();
    let current = c.selected.to_string();
    let (on_picker, on_pick) = (c.on_picker, c.on_pick);
    let select = Select::options(c.key.to_owned(), &options)
        .label(c.label.to_owned())
        .current(Some(&current))
        .appearance(SelectAppearance::Field)
        .control_size(ControlSize::Large)
        .width(c.width)
        .step_closed(true)
        .focus_highlight_color(t.w.accent)
        .open_state(c.picker, on_picker)
        .on_choose(move |s: &mut State, id: &str, _: &mut Tx| {
            if let Ok(i) = id.parse() {
                on_pick(s, i);
            }
        })
        .build(&t.k, overlays);
    labelled(c.label, row().h(32.0).items_center().child(select), t)
}
