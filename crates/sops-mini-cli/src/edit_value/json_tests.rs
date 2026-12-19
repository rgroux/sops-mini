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
