use serde_json::json;

use super::apply;
use crate::edit_value::Change;
use crate::key_path::KeyPath;

fn run(document: &str, path: &str, change: &Change) -> Result<String, String> {
    apply(document, &KeyPath::parse(path).unwrap(), change)
}

#[test]
fn json_set_and_unset_keep_the_key_order() {
    let document = "{\"b\": 1, \"a\": {\"x\": [1, 2]}}";
    let edited = run(document, "a.x[1]", &Change::Set(json!("two"))).unwrap();
    assert_eq!(
        edited,
        "{\n  \"b\": 1,\n  \"a\": {\n    \"x\": [\n      1,\n      \"two\"\n    ]\n  }\n}\n"
    );
    let edited = run(document, "c.d", &Change::Set(json!(null))).unwrap();
    assert!(
        edited.contains("\"c\": {\n    \"d\": null\n  }"),
        "{edited}"
    );
    let edited = run(document, "a.x[0]", &Change::Unset).unwrap();
    assert!(edited.contains("\"x\": [\n      2\n    ]"), "{edited}");
    assert_eq!(
        run(document, "b.c", &Change::Set(json!(1))).unwrap_err(),
        "b: not a map"
    );
    assert_eq!(
        run(document, "z", &Change::Unset).unwrap_err(),
        "z: not found"
    );
}

#[test]
fn json_paths_through_lists() {
    let document = "{\"list\": [{\"k\": 1}, 2], \"n\": null}";
    let edited = run(document, "list[0].k", &Change::Set(json!(5))).unwrap();
    assert!(edited.contains("\"k\": 5"), "{edited}");
    // A null value is replaced by the maps of the path.
    let edited = run(document, "n.a", &Change::Set(json!(1))).unwrap();
    assert!(edited.contains("\"n\": {\n    \"a\": 1\n  }"), "{edited}");
    assert_eq!(
        run(document, "list[2]", &Change::Set(json!(1))).unwrap_err(),
        "list[2]: not found"
    );
    assert_eq!(
        run(document, "list[1][0]", &Change::Set(json!(1))).unwrap_err(),
        "list[1]: not a list"
    );
    assert_eq!(
        run(document, "missing.k", &Change::Unset).unwrap_err(),
        "missing: not found"
    );
    assert!(
        run("[1]", "a", &Change::Unset)
            .unwrap_err()
            .contains("not a map"),
    );
}

/// The parser refuses such a depth: the document written could not be read any more.
#[test]
fn json_path_too_deep_is_refused() {
    let path = KeyPath::parse(&["a"; 200].join(".")).unwrap();
    assert_eq!(
        apply("{}", &path, &Change::Set(json!(1))).unwrap_err(),
        "this change cannot be written in JSON"
    );
}

/// `serde_json` would keep the last one only.
#[test]
fn json_key_written_twice_is_refused() {
    let path = KeyPath::parse("b").unwrap();
    let error = apply(
        r#"{"list": [{"a": 1, "a": 2}]}"#,
        &path,
        &Change::Set(json!(1)),
    )
    .unwrap_err();
    assert!(
        error.starts_with("invalid JSON: key `a` written twice"),
        "{error}"
    );
}
