use rune::{Key, Mods, SecretState};

use super::*;
use crate::state::Page;
use crate::tests::{click, press, shown, tool_page, tree, typed};

fn first(rt: &rune::Runtime<State>) -> String {
    rt.state.password.passwords[0].as_str().to_owned()
}

#[test]
fn defaults_make_five_passwords_on_opening() {
    let rt = tool_page("password", |_| {});
    let p = &rt.state.password;
    assert_eq!(p.options, Options::default());
    assert_eq!(p.passwords.len(), 5);
    assert!(
        rt.find("password-4-value").is_some(),
        "shown as soon as they are made"
    );
    assert_eq!(shown(&rt, "password-0-value"), first(&rt));
    assert!(tree(&rt).contains("Very strong · 129 bits"));
}

#[test]
fn turning_every_type_off_says_so() {
    let mut rt = tool_page("password", |_| {});
    for key in [
        "password-upper",
        "password-lower",
        "password-digits",
        "password-symbols",
    ] {
        click(&mut rt, key);
    }
    assert!(rt.state.password.passwords.is_empty());
    assert!(tree(&rt).contains("Choose at least one kind of character"));
    let again = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("password-again"))
        .unwrap();
    assert!(again.disabled, "Generate again is disabled");
}

#[test]
fn every_chosen_type_is_present_at_length_4() {
    let mut rt = tool_page("password", |_| {});
    click(&mut rt, "password-lower");
    rt.update(|s, _| s.password.set_length(4));
    rt.frame(0.1);
    for p in &rt.state.password.passwords {
        assert_eq!(p.len(), 4);
        assert!(p.bytes().any(|b| b.is_ascii_uppercase()));
        assert!(p.bytes().any(|b| b.is_ascii_digit()));
        assert!(!p.bytes().any(|b| b.is_ascii_lowercase()));
    }
}

#[test]
fn a_length_out_of_range_is_corrected_on_blur() {
    let mut rt = tool_page("password", |_| {});
    click(&mut rt, "password-length");
    press(
        &mut rt,
        Key::Text("a".into()),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    typed(&mut rt, "500");
    rt.frame(0.1);
    assert_eq!(
        rt.state.password.options.length, 20,
        "not applied while typing"
    );
    click(&mut rt, "password-count");
    rt.frame(0.2);
    assert_eq!(rt.state.password.options.length, 128);
    assert_eq!(rt.state.password.length_field.text, "128");
    assert_eq!(rt.state.password.passwords[0].len(), 128);

    press(
        &mut rt,
        Key::Text("a".into()),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    typed(&mut rt, "0");
    click(&mut rt, "password-length");
    rt.frame(0.2);
    assert_eq!(rt.state.password.options.count, 1, "a count of 0 becomes 1");
    assert_eq!(rt.state.password.passwords.len(), 1);
}

#[test]
fn typing_an_allowed_length_applies_at_once() {
    let mut rt = tool_page("password", |_| {});
    click(&mut rt, "password-length");
    press(
        &mut rt,
        Key::Text("a".into()),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    typed(&mut rt, "32");
    rt.frame(0.1);
    assert_eq!(rt.state.password.options.length, 32);
    assert_eq!(rt.state.password.passwords[0].len(), 32);
}

#[test]
fn generate_again_replaces_the_set() {
    let mut rt = tool_page("password", |_| {});
    let before: Vec<String> = rt
        .state
        .password
        .passwords
        .iter()
        .map(|p| p.to_string())
        .collect();
    click(&mut rt, "password-again");
    let after: Vec<String> = rt
        .state
        .password
        .passwords
        .iter()
        .map(|p| p.to_string())
        .collect();
    assert_eq!(after.len(), 5);
    assert!(before.iter().all(|p| !after.contains(p)));
}

#[test]
fn copy_is_a_secret_copy_that_follows_settings() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("password", |s| {
        s.clear_secrets_after = ClearAfter::TenSeconds
    });
    rt.use_clipboard(&board);
    assert!(tree(&rt).contains("on the clipboard for 10 seconds"));
    rt.take_announcements();
    let one = first(&rt);
    click(&mut rt, "password-0-copy");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(one.as_str())
    );
    assert_eq!(shown(&rt, "password-0-copy"), "Copied password 1");
    let said = rt.take_announcements();
    assert!(
        said.iter()
            .any(|(m, _)| m == "Copied. The clipboard is emptied after 10 seconds."),
        "{said:?}"
    );
    assert!(
        said.iter().all(|(m, _)| !m.contains(&one)),
        "the password is not announced"
    );

    click(&mut rt, "password-copy-all");
    let all = board.text().unwrap().to_string();
    assert_eq!(all.lines().count(), 5);
    assert_eq!(all.lines().next(), Some(one.as_str()));
    let _ = SecretState::Holding;
}

#[test]
fn leaving_drops_the_passwords_and_returning_makes_new_ones() {
    let mut rt = tool_page("password", |s| s.password.set_length(24));
    let noted = first(&rt);
    click(&mut rt, "nav-home");
    assert!(rt.state.password.passwords.is_empty(), "dropped on leaving");
    rt.update(|s, _| {
        s.go_at(
            Page::Tool(swiss_core::catalog::find("password").unwrap()),
            0,
        )
    });
    rt.frame(0.1);
    let p = &rt.state.password;
    assert_eq!(p.passwords.len(), 5);
    assert_eq!(p.options.length, 24, "same options");
    assert!(p.passwords.iter().all(|x| x.as_str() != noted));
}
