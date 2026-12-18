// Release builds open without a console window behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod view;

use rune::AppSpec;
use rune_kit::shell::PaneState;
use swiss_core::catalog::{self, TOOLS, Tool};

const WINDOW: (f32, f32) = (1040.0, 720.0);

pub struct State {
    pub sidebar: PaneState,
    pub tool: &'static Tool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            sidebar: PaneState::new(248.0).range(200.0, 400.0),
            tool: &TOOLS[0],
        }
    }
}

impl State {
    pub fn open(&mut self, id: &str) {
        if let Some(tool) = catalog::find(id) {
            self.tool = tool;
        }
    }
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("jwt", |s| s.open("jwt"))],
        ..AppSpec::new("Swiss Tool", WINDOW, State::default, view::view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn clicking_a_sidebar_row_opens_that_tool() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(State::default(), view::view, WINDOW, env);
        rt.frame(0.0);
        assert_eq!(rt.state.tool.id, "base64");

        let (x, y) = rt.find("tool-certificate").expect("the row is on screen");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tool.id, "certificate");
    }
}
