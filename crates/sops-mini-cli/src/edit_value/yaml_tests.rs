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

fn edit(document: &str, path: &str, change: &Change) -> Result<String, String> {
    apply(document, &KeyPath::parse(path).unwrap(), change)
}

#[test]
fn document_starts_and_ends() {
    // A missing final new line is added.
    assert_eq!(edit("a: 1", "a", &Change::Set(json!(2))).unwrap(), "a: 2\n");
    assert_eq!(
        edit("---\na: 1\n", "a", &Change::Set(json!(2))).unwrap(),
        "---\na: 2\n"
    );
    assert_eq!(
        edit("---\n", "a", &Change::Set(json!(1))).unwrap(),
        "a: 1\n"
    );
    assert_eq!(edit("", "a", &Change::Set(json!(1))).unwrap(), "a: 1\n");
    assert_eq!(
        edit("{}\n", "a", &Change::Unset).unwrap_err(),
        "a: not found"
    );
    assert_eq!(
        edit("- a\n", "a", &Change::Set(json!(1))).unwrap_err(),
        "the root of the document is not a map"
    );
}

#[test]
fn quoted_keys_and_values() {
    let document =
        "\"a b\": 1\n'c': 2\n\"d\\\"e\": 3 # three\nf: 'g # h' # note\ni: \"j\" # note\n";
    let edited = edit(document, r#"["a b"]"#, &Change::Set(json!(10))).unwrap();
    assert!(edited.starts_with("a b: 10\n'c': 2\n"), "{edited}");
    let edited = edit(document, "c", &Change::Unset).unwrap();
    assert!(edited.starts_with("\"a b\": 1\n\"d"), "{edited}");
    let edited = edit(document, r#"["d\"e"]"#, &Change::Set(json!(30))).unwrap();
    assert!(edited.contains("d\"e: 30 # three\n"), "{edited}");
    // ` #` inside quotes is not a comment.
    let edited = edit(document, "f", &Change::Set(json!("x"))).unwrap();
    assert!(edited.contains("f: x # note\n"), "{edited}");
    let edited = edit(document, "i", &Change::Set(json!("y"))).unwrap();
    assert!(edited.ends_with("i: y # note\n"), "{edited}");
}

#[test]
fn collections_left_empty_and_block_ends() {
    let edited = edit("a:\n  - x\nb: 1\n", "a[0]", &Change::Unset).unwrap();
    assert_eq!(edited, "a: []\nb: 1\n");
    // The blank lines after a block scalar stay.
    let edited = edit("s: |\n  x\n\nb: 1\n", "s", &Change::Set(json!("y"))).unwrap();
    assert_eq!(edited, "s: y\n\nb: 1\n");
}

#[test]
fn walking_errors() {
    assert_eq!(
        set("empty[0]", json!(1)).unwrap_err(),
        "empty[0]: not found"
    );
    assert_eq!(
        set("db.host[0]", json!(1)).unwrap_err(),
        "db.host: not a list"
    );
}

#[test]
fn changes_that_cannot_be_written_in_place() {
    // The anchor would be lost.
    assert_eq!(
        edit("a: &x 1\nb: *x\n", "a", &Change::Set(json!(2))).unwrap_err(),
        "the edited document is not valid YAML (unknown anchor at line 2 column 4)"
    );
    // A key that is not a string (here the integer 1) cannot be reached by a path.
    assert_eq!(
        edit("1: a\n", "1", &Change::Set(json!("b"))).unwrap_err(),
        "this change cannot be written in place in this document (use `edit`)"
    );
}

/// Without quotes, sops would read numbers.
#[test]
fn strings_that_sops_reads_as_numbers_are_quoted() {
    let run = |value| {
        let path = KeyPath::parse("a").unwrap();
        apply("a: 1\n", &path, &Change::Set(value)).unwrap()
    };
    assert_eq!(run(json!("0644")), "a: \"0644\"\n");
    assert_eq!(run(json!("2020-01-01")), "a: \"2020-01-01\"\n");
    assert_eq!(run(json!("2020-1-1 1:2:3,5")), "a: \"2020-1-1 1:2:3,5\"\n");
    assert_eq!(run(json!("-1_000")), "a: \"-1_000\"\n");
    assert_eq!(run(json!("1.2.3")), "a: 1.2.3\n");
    assert_eq!(
        run(json!({"0X1F": ["quoted0z", "1_0", 5]})),
        "a:\n  \"0X1F\":\n  - quoted0z\n  - \"1_0\"\n  - 5\n"
    );
}

/// Found by fuzzing: the mark hid the indentation of the lines after the first.
#[test]
fn the_byte_order_mark_is_not_part_of_the_document() {
    let path = KeyPath::parse("b").unwrap();
    let edited = apply("\u{feff}a: 1\n", &path, &Change::Set(serde_json::json!(2))).unwrap();
    assert_eq!(edited, "a: 1\nb: 2\n");
}
