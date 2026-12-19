use serde_json::json;

use super::apply;
use crate::edit_value::Change;
use crate::key_path::KeyPath;

const DOCUMENT: &str = "\
# Database
db:
  host: localhost # the server
  password: old
  options:
    - a
    - b
servers:
  - name: one
    port: 80
  - name: two
    port: 81
script: |
  line 1

  # not a comment
  line 3
nested:
  - - x
    - y
empty: {}
nothing:
last: 1
";

fn set(path: &str, value: serde_json::Value) -> Result<String, String> {
    apply(
        DOCUMENT,
        &KeyPath::parse(path).unwrap(),
        &Change::Set(value),
    )
}

fn unset(path: &str) -> Result<String, String> {
    apply(DOCUMENT, &KeyPath::parse(path).unwrap(), &Change::Unset)
}

#[test]
fn set_replaces_only_the_entry() {
    let edited = set("db.password", json!("new: value")).unwrap();
    assert_eq!(
        edited,
        DOCUMENT.replace("  password: old\n", "  password: 'new: value'\n")
    );
    let edited = set("db.host", json!(5432)).unwrap();
    assert!(edited.contains("  host: 5432 # the server\n"), "{edited}");
    assert!(edited.starts_with("# Database\n"));
    let edited = set("servers[1].port", json!("8080")).unwrap();
    assert!(edited.contains("    port: '8080'\n"), "{edited}");
    let edited = set("servers[0].name", json!("first")).unwrap();
    assert!(
        edited.contains("  - name: first\n    port: 80\n"),
        "{edited}"
    );
    let edited = set("db.options[1]", json!({"k": "v"})).unwrap();
    assert!(edited.contains("    - a\n    - k: v\n"), "{edited}");
    let edited = set("script", json!("one")).unwrap();
    assert!(edited.contains("script: one\nnested:"), "{edited}");
    let edited = set("nested[0][1]", json!("z")).unwrap();
    assert!(edited.contains("  - - x\n    - z\n"), "{edited}");
}

#[test]
fn set_creates_missing_keys() {
    let edited = set("db.user", json!("admin")).unwrap();
    assert!(
        edited.contains("    - b\n  user: admin\nservers:"),
        "{edited}"
    );
    let edited = set("new.deep.key", json!(true)).unwrap();
    assert!(
        edited.ends_with("last: 1\nnew:\n  deep:\n    key: true\n"),
        "{edited}"
    );
    let edited = set("empty.a", json!(1)).unwrap();
    assert!(edited.contains("empty:\n  a: 1\nnothing:"), "{edited}");
    let edited = set("nothing.a", json!([1, 2])).unwrap();
    assert!(
        edited.contains("nothing:\n  a:\n  - 1\n  - 2\nlast"),
        "{edited}"
    );
    let edited = set("servers[0].tls", json!(false)).unwrap();
    assert!(
        edited.contains("    port: 80\n    tls: false\n  - name: two"),
        "{edited}"
    );
    let multi = set("db.key", json!("line 1\nline 2")).unwrap();
    assert!(
        multi.contains("  key: |-\n    line 1\n    line 2\n"),
        "{multi}"
    );
}

#[test]
fn unset_removes_only_the_entry() {
    assert_eq!(
        unset("db.host").unwrap(),
        DOCUMENT.replace("  host: localhost # the server\n", "")
    );
    let edited = unset("servers[0].name").unwrap();
    assert!(
        edited.contains("servers:\n  - port: 80\n  - name: two"),
        "{edited}"
    );
    let edited = unset("servers[1]").unwrap();
    assert!(edited.contains("    port: 80\nscript:"), "{edited}");
    let edited = unset("script").unwrap();
    assert!(edited.contains("    port: 81\nnested:"), "{edited}");
    let edited = unset("nested[0][0]").unwrap();
    assert!(edited.contains("nested:\n  - - y\nempty"), "{edited}");
    let edited = apply(
        "a:\n  only: 1\nb: 2\n",
        &KeyPath::parse("a.only").unwrap(),
        &Change::Unset,
    )
    .unwrap();
    assert_eq!(edited, "a: {}\nb: 2\n");
    let edited = apply(
        "only: 1\n",
        &KeyPath::parse("only").unwrap(),
        &Change::Unset,
    )
    .unwrap();
    assert_eq!(edited, "{}\n");
}

#[test]
fn empty_document() {
    let edited = apply(
        "{}\n",
        &KeyPath::parse("a.b").unwrap(),
        &Change::Set(json!("c")),
    )
    .unwrap();
    assert_eq!(edited, "a:\n  b: c\n");
}

#[test]
fn errors_name_the_path() {
    assert_eq!(unset("db.missing").unwrap_err(), "db.missing: not found");
    assert_eq!(
        set("db.host.x", json!(1)).unwrap_err(),
        "db.host: not a map"
    );
    assert_eq!(
        set("db.options.x", json!(1)).unwrap_err(),
        "db.options: not a map"
    );
    assert_eq!(set("db[0]", json!(1)).unwrap_err(), "db: not a list");
    assert_eq!(
        set("servers[5].name", json!(1)).unwrap_err(),
        "servers[5]: not found"
    );
    assert_eq!(
        set("db.list[0]", json!(1)).unwrap_err(),
        "db.list: not found"
    );
}
