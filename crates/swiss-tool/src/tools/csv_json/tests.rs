use super::*;
use crate::tests::{TempDir, click, copied_by, press, tool_page, tree, wait_for};
use rune::{Key, Mods, Runtime};

fn with(text: &str) -> Runtime<State> {
    tool_page("csv-json", |s| s.csv_json.set_text(text))
}

fn json_table(text: &str) -> Runtime<State> {
    tool_page("csv-json", |s| {
        s.csv_json.receive(Handoff::Text {
            text: text.into(),
            target: Target::JsonToCsvTable,
        })
    })
}

fn output(rt: &Runtime<State>) -> &str {
    match &rt.state.csv_json.outcome {
        Outcome::Done { converted, .. } => &converted.text,
        other => panic!("not converted: {other:?}"),
    }
}

#[test]
fn defaults() {
    let mut rt = tool_page("csv-json", |_| {});
    let c = &rt.state.csv_json;
    assert_eq!(c.options, Options::default());
    assert_eq!(c.options.direction, Direction::CsvToJson);
    assert_eq!(c.view, View::Text);
    assert!(tree(&rt).contains("Paste or type CSV to convert it"));
    click(&mut rt, "csv-json-direction-to-csv");
    assert!(tree(&rt).contains("Paste or type JSON to convert it"));
    for name in ["Separator", "Quotes", "Line endings", "Header row"] {
        assert!(tree(&rt).contains(name), "{name}");
    }
}

#[test]
fn a_file_dropped_on_the_page_is_converted() {
    let dir = TempDir::new("csv-drop");
    let path = dir.0.join("orders.csv");
    std::fs::write(&path, "id,name\n1,Ana\n").unwrap();
    let mut rt = tool_page("csv-json", |_| {});
    let at = rt.find("csv-json-output-card");
    rt.drop_files(vec![path], at);
    wait_for(&mut rt, |s| s.csv_json.input.file.is_some());
    assert_eq!(rt.state.csv_json.input.edit.text, "id,name\n1,Ana\n");
    assert!(output(&rt).contains("\"name\": \"Ana\""));
    let shown = tree(&rt);
    assert!(shown.contains("CSV · orders.csv"));
    assert!(shown.contains("1 row · 2 columns · separated by Comma"));

    let bad = dir.0.join("logo.png");
    std::fs::write(&bad, [0x89, b'P', 0, 0xFF]).unwrap();
    click(&mut rt, "csv-json-open");
    rt.resolve_file_dialog(Some(bad)).unwrap();
    wait_for(&mut rt, |s| s.csv_json.input.error.is_some());
    assert!(tree(&rt).contains("logo.png is not text. Only UTF-8 text files can be converted."));
    assert_eq!(rt.state.csv_json.input.edit.text, "id,name\n1,Ana\n");
}

#[test]
fn auto_names_the_separator() {
    let mut rt = with("id;price\n1;2,50");
    assert!(tree(&rt).contains("separated by Semicolon"));
    assert!(output(&rt).contains("\"price\": \"2,50\""));
    rt.update(|s, _| {
        s.csv_json.set_options(|o| o.read = Some(Separator::Comma));
    });
    rt.frame(0.1);
    assert!(tree(&rt).contains("separated by Comma"));
}

#[test]
fn the_switches_change_the_json() {
    let mut rt = with("id,zip,ok\n7,02134,true");
    for part in ["\"id\": 7", "\"zip\": \"02134\"", "\"ok\": true"] {
        assert!(output(&rt).contains(part), "{part}");
    }
    click(&mut rt, "csv-json-types");
    assert!(output(&rt).contains("\"id\": \"7\""));
    click(&mut rt, "csv-json-header");
    assert!(
        output(&rt).starts_with("[\n  [\n    \"id\""),
        "{}",
        output(&rt)
    );
}

#[test]
fn uneven_rows_have_a_note() {
    let rt = with("a,b,c\n1,2,3\n4,5,6\n7,8");
    let shown = tree(&rt);
    assert!(
        shown.contains("1 row has a different number of fields"),
        "{shown}"
    );
    assert!(shown.contains("line 4"));
}

#[test]
fn json_to_csv_with_its_options() {
    let mut rt = tool_page("csv-json", |s| {
        s.csv_json
            .set_options(|o| o.direction = Direction::JsonToCsv);
        s.csv_json.set_text(r#"[{"a":1},{"b":"x,y","a":2}]"#);
    });
    assert_eq!(output(&rt), "a,b\r\n1,\r\n2,\"x,y\"\r\n");
    click(&mut rt, "csv-json-write-header");
    assert_eq!(output(&rt), "1,\r\n2,\"x,y\"\r\n");
    rt.update(|s, _| s.csv_json.set_text("42"));
    rt.frame(0.1);
    assert!(tree(&rt).contains("CSV needs an array or an object"));
}

#[test]
fn swap_moves_the_output_into_the_input() {
    let mut rt = with("a,b\n1,2");
    let json = output(&rt).to_owned();
    click(&mut rt, "csv-json-swap");
    let c = &rt.state.csv_json;
    assert_eq!(c.options.direction, Direction::JsonToCsv);
    assert_eq!(c.input.edit.text, json);
    assert_eq!(output(&rt), "a,b\r\n1,2\r\n");
}

#[test]
fn a_json_array_as_a_table() {
    let items: Vec<String> = (1..=12)
        .map(|i| format!("{{\"order\":{i},\"name\":\"n{i}\"}}"))
        .collect();
    let mut rt = json_table(&format!("[{}]", items.join(",")));
    assert_eq!(rt.state.csv_json.converted().unwrap().rows.len(), 12);
    let shown = tree(&rt);
    for part in [
        "\"order\"",
        "\"name\"",
        "n1",
        "Select a row to copy it as CSV.",
    ] {
        assert!(shown.contains(part), "{part}");
    }
    crate::tests::tab_to(&mut rt, "csv-json-table");
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Down, Mods::default());
    assert!(tree(&rt).contains("Row 2 selected. Ctrl+C copies it as CSV."));
    let copied = copied_by(&mut rt, |rt| press(rt, Key::Command('c'), Mods::CMD));
    assert_eq!(copied, "2,n2");
    let copied = copied_by(&mut rt, |rt| click(rt, "csv-json-copy"));
    assert!(copied.starts_with("order,name\r\n1,n1"), "the whole output");
}

#[test]
fn a_csv_row_is_copied_as_json() {
    let mut rt = with("id,name\n1,Ana\n2,Jo");
    click(&mut rt, "csv-json-view-table");
    crate::tests::tab_to(&mut rt, "csv-json-table");
    press(&mut rt, Key::End, Mods::default());
    let copied = copied_by(&mut rt, |rt| press(rt, Key::Command('c'), Mods::CMD));
    assert!(
        copied.contains("\"name\": \"Jo\"") && !copied.contains("Ana"),
        "{copied}"
    );
}

#[test]
fn more_than_200_columns_show_the_first_200() {
    let names: Vec<String> = (0..250).map(|i| format!("c{i}")).collect();
    let mut rt = with(&format!("{0}\n{0}", names.join(",")));
    click(&mut rt, "csv-json-view-table");
    assert!(tree(&rt).contains("The table shows the first 200 of 250 columns."));
}

#[test]
fn a_hundred_thousand_rows_draw_only_the_visible_ones() {
    let mut text = String::from("id,name\n");
    for i in 1..=100_000 {
        text.push_str(&format!("{i},name {i}\n"));
    }
    let mut rt = tool_page("csv-json", |s| {
        s.csv_json.view = View::Table;
        s.csv_json.set_text(&text);
    });
    assert_eq!(rt.state.csv_json.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Working…"));
    wait_for(&mut rt, |s| s.csv_json.converted().is_some());
    rt.frame(0.1);
    assert!(rt.elements().len() < 1_500, "{}", rt.elements().len());
    crate::tests::tab_to(&mut rt, "csv-json-table");
    press(&mut rt, Key::End, Mods::default());
    for _ in 0..30 {
        rt.frame(0.05);
    }
    assert!(tree(&rt).contains("Row 100,000 selected."));
    assert!(tree(&rt).contains("name 100000"));
    assert!(rt.elements().len() < 1_500, "{}", rt.elements().len());
}

#[test]
fn an_unclosed_quote_moves_the_cursor() {
    let mut rt = with("a,b\n1,2\n\"abc,3\n4,5");
    let shown = tree(&rt);
    assert!(shown.contains("never closed"), "{shown}");
    assert!(shown.contains("Fix the error to see the result."));
    click(&mut rt, "csv-json-error-go");
    let input = &rt.state.csv_json.input.edit;
    assert!(input.focused);
    assert_eq!(input.focus, 8, "line 3, column 1");
}
