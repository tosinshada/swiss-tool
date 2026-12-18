use super::*;
use crate::tests::{click, tool_page, tree, wait_for};

#[test]
fn defaults_show_the_hint() {
    let rt = tool_page("json-yaml", |_| {});
    assert_eq!(rt.state.json_yaml.direction, Direction::JsonToYaml);
    assert!(tree(&rt).contains("Paste or type JSON to convert it"));
}

#[test]
fn json_to_yaml_and_swap() {
    let mut rt = tool_page("json-yaml", |s| s.json_yaml.set_text(r#"{"a": 1}"#));
    assert_eq!(rt.state.json_yaml.output(), Some("a: 1\n"));
    click(&mut rt, "json-yaml-swap");
    let j = &rt.state.json_yaml;
    assert_eq!(j.direction, Direction::YamlToJson);
    assert_eq!(j.input.text, "a: 1\n");
    assert_eq!(j.output(), Some("{\n  \"a\": 1\n}"));
}

#[test]
fn nested_object_and_quoted_strings() {
    let rt = tool_page("json-yaml", |s| {
        s.json_yaml.set_text(
            r#"{"name": "api", "ports": [80, 443], "tls": {"enabled": true}, "v": "true"}"#,
        )
    });
    assert_eq!(
        rt.state.json_yaml.output(),
        Some("name: api\nports:\n  - 80\n  - 443\ntls:\n  enabled: true\nv: \"true\"\n")
    );
}

#[test]
fn yaml_to_json_with_notes() {
    let mut rt = tool_page("json-yaml", |_| {});
    click(&mut rt, "json-yaml-direction-yaml-→-json");
    assert!(tree(&rt).contains("Paste or type YAML to convert it"));
    rt.update(|s, _| {
        s.json_yaml
            .set_text("# replicas for prod\nenabled: yes\nreplicas: 3\n")
    });
    rt.frame(0.1);
    assert_eq!(
        rt.state.json_yaml.output(),
        Some("{\n  \"enabled\": \"yes\",\n  \"replicas\": 3\n}")
    );
    let t = tree(&rt);
    assert!(t.contains("Comments are not kept in JSON"));
    assert!(t.contains("YAML 1.2 reads yes, no, on and off as text, not as true or false."));
}

#[test]
fn errors_keep_the_input_and_point_to_the_place() {
    let mut rt = tool_page("json-yaml", |s| {
        s.json_yaml.set_direction(Direction::YamlToJson);
        s.json_yaml.set_text("x: 1\nratio: .nan\n");
    });
    assert!(tree(&rt).contains("Line 2, column 8: JSON has no value for not-a-number."));
    assert_eq!(rt.state.json_yaml.input.text, "x: 1\nratio: .nan\n");
    click(&mut rt, "json-yaml-error-go");
    assert_eq!(rt.state.json_yaml.input.anchor, 12);

    rt.update(|s, _| s.json_yaml.set_text("a: 1\n---\nb: 2\n"));
    rt.frame(0.1);
    assert!(tree(&rt).contains("this YAML has 2 documents. One document is converted at a time."));

    rt.update(|s, _| {
        s.json_yaml.set_direction(Direction::JsonToYaml);
        s.json_yaml.set_text("[1, 2,]");
    });
    rt.frame(0.1);
    assert!(tree(&rt).contains("Line 1, column 7: JSON does not allow a comma before `]`."));
}

#[test]
fn receive_picks_the_direction() {
    let mut rt = tool_page("json-yaml", |_| {});
    rt.update(|s, _| {
        s.json_yaml.receive(crate::handoff::Handoff::Text {
            text: "a: 1".into(),
            target: Target::YamlToJson,
        })
    });
    assert_eq!(rt.state.json_yaml.direction, Direction::YamlToJson);
    assert!(rt.state.json_yaml.output().is_some());
}

#[test]
fn large_input_works_in_the_background() {
    let big = format!("[{}]", vec!["{\"k\": \"value\"}"; 80_000].join(","));
    assert!(big.len() > ON_WORKER);
    let mut rt = tool_page("json-yaml", |s| s.json_yaml.set_text(&big));
    assert_eq!(rt.state.json_yaml.outcome, Outcome::Working);
    wait_for(&mut rt, |s| s.json_yaml.output().is_some());
    assert!(
        rt.state
            .json_yaml
            .output()
            .unwrap()
            .starts_with("- k: value\n")
    );
}
