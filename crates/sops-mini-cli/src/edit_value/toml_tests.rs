use serde_json::json;

use super::apply;
use crate::edit_value::Change;
use crate::key_path::KeyPath;

const DOCUMENT: &str = "\
# Settings
title = \"app\" # name

[db]
password = \"old\"
ports = [1, 2]

[[servers]]
name = \"one\"

[[servers]]
name = \"two\"
";

fn run(path: &str, change: &Change) -> Result<String, String> {
    apply(DOCUMENT, &KeyPath::parse(path).unwrap(), change)
}

#[test]
fn toml_set_and_unset_keep_comments() {
    let edited = run("db.password", &Change::Set(json!("new"))).unwrap();
    assert_eq!(
        edited,
        DOCUMENT.replace("password = \"old\"", "password = \"new\"")
    );
    let edited = run("servers[1].name", &Change::Set(json!("deux"))).unwrap();
    assert!(edited.contains("name = \"deux\""), "{edited}");
    let edited = run("db.ports[0]", &Change::Set(json!(10))).unwrap();
    assert!(edited.contains("ports = [10, 2]"), "{edited}");
    let edited = run("db.user.name", &Change::Set(json!("admin"))).unwrap();
    assert!(edited.contains("[db.user]\nname = \"admin\""), "{edited}");
    // The comment above a key goes with it.
    let edited = run("title", &Change::Unset).unwrap();
    assert!(!edited.contains("title"), "{edited}");
    assert!(edited.starts_with("\n[db]"), "{edited}");
    let edited = run("servers[0]", &Change::Unset).unwrap();
    assert!(!edited.contains("\"one\""), "{edited}");
    assert_eq!(
        run("db.x", &Change::Set(json!(null))).unwrap_err(),
        "TOML has no null value"
    );
    assert_eq!(
        run("title.x", &Change::Set(json!(1))).unwrap_err(),
        "title: not a map"
    );
    assert_eq!(
        run("servers[9]", &Change::Unset).unwrap_err(),
        "servers[9]: not found"
    );
}

#[test]
fn toml_values_of_every_json_type() {
    let edited = run(
        "db.extra",
        &Change::Set(json!({"on": true, "ratio": 0.5, "tags": ["a", "b"], "inner": {"n": 1}})),
    )
    .unwrap();
    assert!(
        edited.contains(
            "extra = { on = true, ratio = 0.5, tags = [\"a\", \"b\"], inner = { n = 1 } }"
        ),
        "{edited}"
    );
    assert_eq!(
        run("db.list", &Change::Set(json!([1, null]))).unwrap_err(),
        "TOML has no null value"
    );
}

#[test]
fn toml_inline_tables_and_arrays() {
    let document = "point = { x = 1 }\nitems = [{ name = \"a\" }, { name = \"b\" }]\n";
    let run = |path: &str, change: &Change| apply(document, &KeyPath::parse(path).unwrap(), change);
    // A missing map inside an inline table is an inline table too.
    let edited = run("point.label.text", &Change::Set(json!("p"))).unwrap();
    assert!(
        edited.starts_with("point = { x = 1 , label = { text = \"p\" } }"),
        "{edited}"
    );
    let edited = run("items[1].name", &Change::Set(json!("B"))).unwrap();
    assert!(edited.contains("{ name = \"B\" }"), "{edited}");
    let edited = run("items[0]", &Change::Unset).unwrap();
    assert!(edited.contains("items = [ { name = \"b\" }]"), "{edited}");
    assert_eq!(
        run("items[2]", &Change::Set(json!(1))).unwrap_err(),
        "items[2]: not found"
    );
    assert_eq!(
        run("point[0]", &Change::Set(json!(1))).unwrap_err(),
        "point: not a list"
    );
}

#[test]
fn toml_arrays_of_tables() {
    let edited = run(
        "servers[0]",
        &Change::Set(json!({"name": "uno", "port": 80})),
    )
    .unwrap();
    assert!(
        edited.contains("[[servers]]\nname = \"uno\"\nport = 80\n"),
        "{edited}"
    );
    assert!(edited.contains("name = \"two\""), "{edited}");
    assert_eq!(
        run("servers[0]", &Change::Set(json!("x"))).unwrap_err(),
        "servers[0]: an item of an array of tables must be a map (use --json)"
    );
    assert_eq!(
        run("servers[0]", &Change::Set(json!({"x": null}))).unwrap_err(),
        "TOML has no null value"
    );
}

#[test]
fn toml_missing_keys() {
    assert_eq!(
        run("nothing.here", &Change::Unset).unwrap_err(),
        "nothing: not found"
    );
    // A list is never created: its index would not exist.
    assert_eq!(
        run("nothing[0]", &Change::Set(json!(1))).unwrap_err(),
        "nothing: not found"
    );
}

/// The parser refuses such a depth: the document written could not be read any more.
#[test]
fn toml_path_too_deep_is_refused() {
    let path = KeyPath::parse(&["a"; 200].join(".")).unwrap();
    assert_eq!(
        apply("b = 1\n", &path, &Change::Set(json!(1))).unwrap_err(),
        "this change cannot be written in TOML"
    );
}
