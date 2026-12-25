use swiss_core::sql::Case;

use super::*;
use crate::tests::{click, tool_page, tree, typed, wait_for};

const CALL: &str = "exec sp_executesql N'SELECT * FROM Users WHERE Id = @id',N'@id int',@id=5";

#[test]
fn defaults() {
    let rt = tool_page("sql", |_| {});
    assert_eq!(rt.state.sql.options, Options::default());
    let t = tree(&rt);
    assert!(t.contains("Paste or type SQL to format it"));
    assert!(t.contains("It does not check that a query is valid."));
    assert!(
        rt.find("sql-expand").is_none(),
        "the switch is for SQL Server"
    );
}

#[test]
fn typing_formats_and_minify_minifies() {
    let mut rt = tool_page("sql", |_| {});
    click(&mut rt, "sql-input");
    typed(&mut rt, "select a , b from t");
    rt.frame(0.1);
    assert_eq!(rt.state.sql.output(), Some("select\n  a,\n  b\nfrom\n  t"));
    rt.state.sql.set_options(|o| o.format.case = Case::Upper);
    click(&mut rt, "sql-mode-minify");
    assert_eq!(rt.state.sql.output(), Some("SELECT a,b FROM t"));
    assert!(
        rt.find("sql-indent-trigger").is_none(),
        "Indent is for Format"
    );
}

#[test]
fn a_call_is_expanded_until_the_switch_is_off() {
    let mut rt = tool_page("sql", |s| s.sql.receive(Handoff::text(CALL)));
    assert_eq!(rt.state.sql.options.format.dialect, Dialect::SqlServer);
    assert!(
        rt.state
            .sql
            .output()
            .unwrap()
            .starts_with("DECLARE @id int = 5;\n\nSELECT")
    );
    assert!(tree(&rt).contains("Expanded 1 sp_executesql call."));
    click(&mut rt, "sql-expand");
    assert!(rt.state.sql.output().unwrap().contains("sp_executesql"));

    rt.update(|s, _| {
        s.sql.options.expand = true;
        s.sql.set_text("exec sp_executesql @sql");
    });
    rt.frame(0.1);
    assert_eq!(rt.state.sql.output(), Some("exec sp_executesql @sql"));
    assert!(tree(&rt).contains("the statement is in a variable, so it cannot be expanded."));
}

#[test]
fn an_error_moves_the_cursor_and_a_warning_does_not_stop_the_result() {
    let mut rt = tool_page("sql", |s| s.sql.set_text("select 'abc from t"));
    assert!(
        tree(&rt).contains("Line 1, column 8: the text that starts here has no closing quote.")
    );
    assert!(rt.state.sql.output().is_none());
    click(&mut rt, "sql-error-go");
    let input = &rt.state.sql.input;
    assert_eq!((input.focused, input.anchor, input.focus), (true, 7, 7));

    rt.update(|s, _| s.sql.set_text("select (a + b from t"));
    rt.frame(0.1);
    assert!(tree(&rt).contains("Line 1, column 8: this `(` has no matching `)`."));
    assert!(rt.state.sql.output().is_some());
}

#[test]
fn large_input_works_in_the_background() {
    let big = "select a, b from t where c = 1;\n".repeat(40_000);
    let mut rt = tool_page("sql", |s| s.sql.set_text(&big));
    assert_eq!(rt.state.sql.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Working…"));
    // Unoptimised, this takes longer than `wait_for` allows on a busy machine.
    let start = std::time::Instant::now();
    while rt.state.sql.output().is_none() {
        assert!(start.elapsed() < std::time::Duration::from_secs(60));
        std::thread::sleep(std::time::Duration::from_millis(20));
        rt.frame(0.02);
    }
}

#[test]
fn copy_gives_the_output() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("sql", |s| s.sql.set_text("select 1"));
    rt.use_clipboard(&board);
    click(&mut rt, "sql-copy");
    wait_for(&mut rt, |s| s.sql.copied.is("sql-copy"));
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("select\n  1")
    );
}
