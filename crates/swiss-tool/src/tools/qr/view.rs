//! The QR code page: the Make and Read choice; Content, options and Preview for Make; the drop
//! area, image and results for Read.

use rune::{Color, El, ImageFilter, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{CodeEditor, ControlSize, Select, SelectAppearance, SelectOption};
use swiss_core::catalog::Tool;
use swiss_core::qr::{Level, Margin};

use super::{Mode, Opened, Qr, SIZES};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui;

/// Below this content width the two cards stack.
const STACK_BELOW: f32 = 720.0;
/// The right-hand card's width.
const SIDE_WIDTH: f32 = 320.0;
/// The preview's white box and the code inside it.
const PREVIEW_BOX: f32 = 264.0;
const PREVIEW_CODE: f32 = 228.0;
/// The longest content shown in the preview's label.
const LABEL_CHARS: usize = 200;

const LEVEL_LABELS: [&str; 4] = ["Low", "Medium", "Quartile", "High"];

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> El {
    let q = &s.qr;
    let stacked = main_width - 56.0 < STACK_BELOW;
    let trailing = row()
        .gap(8.0)
        .items_center()
        .child(ui::segmented(
            "qr-mode",
            "Mode",
            &["Make", "Read"],
            (q.mode == Mode::Read) as usize,
            super::set_mode,
            t,
        ))
        .child(favourite_button(s, tool, t));
    let page = col()
        .key("qr")
        .w_full()
        .gap(14.0)
        .on_drop_files(
            |s: &mut State, paths: &[std::path::PathBuf], _tx: &mut Tx| s.qr.drop_files(paths),
        )
        .on_drop_hover(|s: &mut State, over: bool, _tx: &mut Tx| s.qr.drop_hover = over)
        .child(ui::page_header(
            "QR code",
            "Make a QR code, or read one from an image or the clipboard.",
            Some(trailing),
            t,
        ));
    match q.mode {
        Mode::Make => page.child(make(q, stacked, t, overlays)),
        Mode::Read => page.child(read(q, stacked, t)),
    }
}

fn side_by_side(main: El, side: El, stacked: bool) -> El {
    if stacked {
        col().w_full().gap(14.0).child(main).child(side.w_full())
    } else {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(main.grow(1.0).min_w(0.0))
            .child(side.w(SIDE_WIDTH))
    }
}

fn card(key: &str, label: &str, t: &Theme) -> El {
    ui::card(t)
        .key(key.to_owned())
        .role("region")
        .label(label.to_owned())
        .gap(14.0)
        .px(16.0)
        .py(14.0)
}

fn labelled(caption: &str, control: El, t: &Theme) -> El {
    col()
        .gap(6.0)
        .child(text(caption.to_owned()).font(ty::CAPTION).color(t.w.muted))
        .child(control)
}

fn alert(key: &str, message: &str, t: &Theme) -> El {
    row()
        .key(key.to_owned())
        .role("alert")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(icon(&icons::ERROR, 16.0).color(t.w.bad))
        .child(
            text(message.to_owned())
                .font(ty::BODY)
                .color(t.w.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn select(key: &str, label: &str, options: &[SelectOption], current: &str, t: &Theme) -> Select {
    Select::options(key.to_owned(), options)
        .label(label.to_owned())
        .current(Some(current))
        .appearance(SelectAppearance::Field)
        .control_size(ControlSize::Large)
        .width(130.0)
        .step_closed(true)
        .help(label.to_owned())
        .focus_highlight_color(t.w.accent)
}

// Make.

fn make(q: &Qr, stacked: bool, t: &Theme, overlays: &mut Vec<El>) -> El {
    let w = &t.w;
    let editor = CodeEditor::new(&q.content)
        .key("qr-content")
        .label("Content")
        .placeholder("Text or a URL")
        .line_numbers(false)
        .highlight_active_line(false)
        .highlight_matching_brackets(false)
        .indent_with_tab(false)
        // Tabbing in scrolls the caret into view, even in a box taller than the window.
        .reveal_caret_on_focus(true)
        .wrap_anywhere(true)
        .plain()
        .padding(12.0, 10.0)
        .style(TextStyle::new(14.0, 400.0).lh(20.0))
        .on_edit(|s: &mut State| &mut s.qr.content)
        .on_change(super::content_changed)
        .build(&t.k)
        .w_full()
        .h_full();
    let mut field = col()
        .w_full()
        .h(120.0)
        .radius(4.0)
        .fill(w.field)
        .border(1.0, w.field_border)
        .clip_rounded(4.0)
        .child(editor);
    field = ui::input_edge(field, q.content.focused, t);

    let mut content = card("qr-content-card", "Content", t)
        .child(ui::heading("Content", t))
        .child(
            col().w_full().gap(6.0).child(field).child(
                text(super::character_count(&q.content.text))
                    .key("qr-count")
                    .font(ty::CAPTION)
                    .color(w.faint),
            ),
        );
    if let Some(error) = &q.make_error {
        content = content.child(alert("qr-error", error, t));
    }
    let level = Level::ALL.iter().position(|&l| l == q.level).unwrap_or(1);
    content = content.child(
        col()
            .gap(6.0)
            .child(labelled(
                "Error correction",
                ui::segmented(
                    "qr-level",
                    "Error correction",
                    &LEVEL_LABELS,
                    level,
                    super::pick_level,
                    t,
                ),
                t,
            ))
            .child(
                text(q.level.explanation())
                    .key("qr-level-note")
                    .font(ty::CAPTION)
                    .color(w.faint)
                    .wrap(),
            ),
    );

    let sizes: Vec<SelectOption> = SIZES
        .iter()
        .map(|&px| SelectOption::new(px.to_string(), format!("{px} px")))
        .collect();
    let size = select("qr-size", "Size", &sizes, &q.size.to_string(), t)
        .open_state(&q.size_picker, |s: &mut State| &mut s.qr.size_picker)
        .on_choose(|s: &mut State, id: &str, _tx: &mut Tx| {
            if let Ok(px) = id.parse() {
                s.qr.set_size(px);
            }
        })
        .build(&t.k, overlays);
    let margins: Vec<SelectOption> = Margin::ALL
        .iter()
        .map(|m| SelectOption::new(m.modules().to_string(), m.label()))
        .collect();
    let margin = select(
        "qr-margin",
        "Margin",
        &margins,
        &q.margin.modules().to_string(),
        t,
    )
    .open_state(&q.margin_picker, |s: &mut State| &mut s.qr.margin_picker)
    .on_choose(|s: &mut State, id: &str, _tx: &mut Tx| {
        if let Some(&m) = Margin::ALL.iter().find(|m| m.modules().to_string() == id) {
            s.qr.set_margin(m);
        }
    })
    .build(&t.k, overlays);
    content = content.child(
        row()
            .gap(18.0)
            .child(labelled(
                "Size",
                row().h(32.0).items_center().child(size),
                t,
            ))
            .child(labelled(
                "Margin",
                row().h(32.0).items_center().child(margin),
                t,
            )),
    );

    side_by_side(content, preview(q, t), stacked)
}

fn preview(q: &Qr, t: &Theme) -> El {
    let w = &t.w;
    let boxed = el()
        .w(PREVIEW_BOX)
        .h(PREVIEW_BOX)
        .padding((PREVIEW_BOX - PREVIEW_CODE) / 2.0)
        .radius(6.0)
        .border(1.0, w.card_border)
        .center();
    let shown = match &q.made {
        Some(made) => {
            let content: String = q.content.text.chars().take(LABEL_CHARS).collect();
            let more = if q.content.text.chars().count() > LABEL_CHARS {
                "…"
            } else {
                ""
            };
            boxed.fill(Color::srgb_u8(255, 255, 255)).child(
                el().key("qr-preview")
                    .role("img")
                    .label(format!("QR code for {content}{more}"))
                    .size(PREVIEW_CODE, PREVIEW_CODE)
                    .pixels_fit(&made.preview, SurfaceFit::Fit)
                    .image_filter(ImageFilter::Nearest),
            )
        }
        None => boxed.fill(w.field).child(
            text(if q.make_error.is_some() {
                "No preview"
            } else {
                "Type text or a URL to make a code"
            })
            .key("qr-preview-hint")
            .font(ty::BODY)
            .color(w.muted)
            .wrap(),
        ),
    };
    let ready = q.made.is_some();
    let copy = ui::primary_button(
        "qr-copy-image",
        if q.copied.is_some() {
            "Copied"
        } else {
            "Copy image"
        },
        None,
        ready,
        super::copy_image,
        t,
    );
    let actions = row()
        .w_full()
        .gap(8.0)
        .child(copy.grow(1.0).h(32.0).justify_center())
        .child(
            ui::button("qr-save-png", "Save PNG", ready, super::save_png, t)
                .grow(1.0)
                .h(32.0)
                .justify_center(),
        )
        .child(
            ui::button("qr-save-svg", "Save SVG", ready, super::save_svg, t)
                .grow(1.0)
                .h(32.0)
                .justify_center(),
        );
    let mut card = card("qr-preview-card", "Preview", t)
        .gap(12.0)
        .child(ui::heading("Preview", t))
        .child(row().w_full().justify_center().child(shown))
        .child(actions.mt(4.0));
    if let Some(note) = &q.save_note {
        card = card.child(
            text(note.clone())
                .key("qr-save-note")
                .font(ty::CAPTION)
                .color(w.muted)
                .wrap(),
        );
    }
    card
}

// Read.

fn read_actions(t: &Theme) -> Vec<El> {
    vec![
        ui::primary_button(
            "qr-open",
            "Open image",
            Some(&icons::FOLDER),
            true,
            super::open_image,
            t,
        ),
        ui::button("qr-paste", "Paste image", true, super::paste_image, t),
    ]
}

fn read(q: &Qr, stacked: bool, t: &Theme) -> El {
    let w = &t.w;
    let mut area = col().key("qr-read").w_full().gap(14.0);
    if q.opened.is_some() {
        area = area.child(row().gap(8.0).children(read_actions(t)));
    }
    if let Some(error) = &q.read_error {
        area = area.child(alert("qr-read-error", error, t));
    }
    if let Some(note) = &q.read_note {
        area = area.child(
            text(note.clone())
                .key("qr-read-note")
                .role("status")
                .font(ty::CAPTION)
                .color(w.muted)
                .wrap(),
        );
    }
    if q.is_reading() {
        area = area.child(
            text("Reading…")
                .key("qr-reading")
                .role("status")
                .font(ty::CAPTION)
                .color(w.muted),
        );
    }
    match &q.opened {
        None => area.child(
            ui::drop_area(
                "qr-drop",
                "Drop an image here",
                "PNG, JPEG, GIF and WebP images",
                read_actions(t),
                q.drop_hover,
                t,
            )
            .min_h(360.0)
            .justify_center(),
        ),
        Some(opened) => area.child(side_by_side(
            image_card(opened, t),
            results(q, opened, t),
            stacked,
        )),
    }
}

fn image_card(opened: &Opened, t: &Theme) -> El {
    let w = &t.w;
    card("qr-image-card", "Image", t)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(ui::heading("Image", t))
                .child(
                    text(opened.name.clone())
                        .key("qr-image-name")
                        .font(ty::CAPTION)
                        .color(w.faint)
                        .grow(1.0)
                        .min_w(0.0),
                ),
        )
        .child(
            col()
                .w_full()
                .h(340.0)
                .padding(8.0)
                .radius(4.0)
                .fill(w.field)
                .border(1.0, w.field_border)
                .child(
                    el().key("qr-image")
                        .role("img")
                        .label(opened.name.clone())
                        .w_full()
                        .h_full()
                        .pixels_fit(&opened.preview, SurfaceFit::Fit),
                ),
        )
}

fn results(q: &Qr, opened: &Opened, t: &Theme) -> El {
    let w = &t.w;
    let mut card = card("qr-results", "Results", t).child(ui::heading("Results", t));
    if opened.found.is_empty() {
        return card.child(
            row()
                .key("qr-no-code")
                .role("status")
                .w_full()
                .gap(8.0)
                .items_start()
                .child(icon(&icons::INFO, 16.0).color(w.warn_icon))
                .child(
                    text(super::found_message(0))
                        .font(ty::BODY)
                        .color(w.text)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    for (i, found) in opened.found.iter().enumerate() {
        let copied = q.read_copied.is_some_and(|(c, _)| c == i);
        card = card.child(
            col()
                .key(format!("qr-result-{i}"))
                .w_full()
                .gap(8.0)
                .padding(10.0)
                .radius(4.0)
                .fill(w.field)
                .border(1.0, w.field_border)
                .child(
                    text(found.clone())
                        .font(ty::BODY)
                        .color(w.text)
                        .wrap_anywhere()
                        .selectable(true),
                )
                .child(row().w_full().justify_end().child(ui::button(
                    format!("qr-result-copy-{i}"),
                    if copied { "Copied" } else { "Copy" },
                    true,
                    super::copy_result(i),
                    t,
                ))),
        );
    }
    card
}
