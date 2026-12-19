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
