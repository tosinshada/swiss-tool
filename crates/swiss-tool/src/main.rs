// Release builds open without a console window behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clock;
mod handoff;
mod pages;
mod prefs;
mod scenes;
mod secrets;
mod shell;
mod smart_paste;
mod state;
mod theme;
mod tools;
mod ui;
mod view;

use rune::{App, AppSpec};

pub use state::State;

/// The window's size on first run, and the smallest it can be made.
pub const WINDOW: (f32, f32) = (1040.0, 720.0);
pub const MIN_WINDOW: (f32, f32) = (640.0, 480.0);

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: scenes::SCENES,
        min_size: Some(MIN_WINDOW),
        families: (theme::SANS_FAMILIES, theme::MONO_FAMILIES),
        setup: Some(|s, waker| {
            s.base64.setup(waker.clone());
            s.certificate.setup(waker.clone());
            s.keys.setup(waker.clone());
            s.qr.setup(waker.clone());
            s.hash.setup(waker.clone());
            s.escape.setup(waker.clone());
            s.json.setup(waker.clone());
            s.jwt.setup(waker.clone());
            s.json_yaml.setup(waker.clone());
            s.csv_json.setup(waker.clone());
            s.xml.setup(waker.clone());
            s.sql.setup(waker.clone());
            s.regex.setup(waker.clone());
            s.compare.setup(waker);
        }),
        poll: Some(|s, clock, tx| {
            let showing_jwt = matches!(s.page, state::Page::Tool(t) if t.id == "jwt");
            let showing_timestamp = matches!(s.page, state::Page::Tool(t) if t.id == "timestamp");
            let base64 = s.base64.poll(clock);
            let certificate = s.certificate.poll(clock, tx);
            let keys = s.keys.poll(s.clock.now(), clock, tx);
            let qr = s.qr.poll(clock, tx);
            let simple = s.url.poll(clock)
                | s.html.poll(clock)
                | s.hash.poll(clock, tx)
                | s.password.poll(clock)
                | s.escape.poll(clock)
                | s.json.poll(clock, tx)
                | s.json_yaml.poll(clock)
                | s.csv_json.poll(clock)
                | s.xml.poll(clock)
                | s.sql.poll(clock)
                | s.number_base.poll(clock)
                | s.uuid.poll(clock, s.clock.now_ms())
                | s.regex.poll()
                | s.compare.poll()
                | s.timestamp.poll(showing_timestamp, clock, tx);
            s.jwt.poll(showing_jwt, clock, tx) || base64 || certificate || keys || qr || simple
        }),
        ..AppSpec::new("Swiss Tool", WINDOW, State::default, view::view)
    }
}

/// The id of the icon resource that `build.rs` compiles into the executable.
#[cfg(windows)]
const ICON_RESOURCE: u16 = 1;

/// The app with its window-wide keys, as the real run and headless tests both use it.
pub fn app() -> App<State> {
    // Every window shows the executable's own icon rather than Windows' default one.
    #[cfg(windows)]
    rune::set_app_icon_resource(ICON_RESOURCE);
    App::new(spec()).on_key_capture(shell::search::on_key_capture)
}

fn main() {
    // Rune's command-line tools (`--snap`, `--tree`, `--list-scenes` and the rest) render with
    // defaults and never touch the user's settings file. Rune leaves them out of release builds,
    // which always open normally, whatever the arguments.
    if cfg!(debug_assertions) && std::env::args().skip(1).any(|a| a.starts_with("--")) {
        app().run();
        return;
    }

    let store = prefs::Store::open();
    let saved = store.load();
    let placement = saved.window;
    let scheme = saved.theme.color_scheme();
    let state = State::from_saved(saved, store);

    let mut app = app()
        .with_state(state)
        .color_scheme(scheme)
        .on_placement(|s, placement, _| {
            s.store.save_window(placement);
            false
        })
        .on_close(|s, _| s.on_close());
    if let Some(placement) = placement {
        app = app.window_placement(placement);
    }
    app.run();
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod release_tests;

#[cfg(test)]
mod a11y_tests;
