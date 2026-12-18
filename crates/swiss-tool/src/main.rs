// Release builds open without a console window behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pages;
mod prefs;
mod scenes;
mod shell;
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
        setup: Some(|s, waker| s.base64.setup(waker)),
        poll: Some(|s, clock, _tx| s.base64.poll(clock)),
        ..AppSpec::new("Swiss Tool", WINDOW, State::default, view::view)
    }
}

/// The app with its window-wide keys, as the real run and headless tests both use it.
pub fn app() -> App<State> {
    App::new(spec()).on_key_capture(shell::search::on_key_capture)
}

fn main() {
    // Rune's command-line tools (`--snap`, `--tree`, `--list-scenes` and the rest) render with
    // defaults and never touch the user's settings file.
    if std::env::args().skip(1).any(|a| a.starts_with("--")) {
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
