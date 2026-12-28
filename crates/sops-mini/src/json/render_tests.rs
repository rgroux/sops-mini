//! Unit tests of `json/render.rs`: the expected texts are those written by sops 3.13.3.

use serde_json::{Value, json};

use super::{append_member, go_json_float, render, write_string};
use crate::json::node::Node;

#[test]
fn layout_is_the_one_of_sops() {
    let value = json!({"a": 1, "list": ["x", [], {}, {"k": null}], "empty": {}});
    let Node::Object(document) = Node::from(value) else {
        unreachable!()
    };
    assert_eq!(
        render(&document),
        "{\n\t\"a\": 1,\n\t\"list\": [\n\t\t\"x\",\n\t\t[],\n\t\t{},\n\t\t{\n\t\t\t\"k\": null\n\t\t}\n\t],\n\t\"empty\": {}\n}\n"
    );
    assert_eq!(render(&Vec::new()), "{}\n");
}

#[test]
fn strings_are_escaped_like_go() {
    // `\u` sequences of Go, built here so that the expected text reads unambiguously.
    let escape = |hex: &str| format!("\\u{hex}");
    let mut text = String::new();
    write_string(
        &mut text,
        "<a&b> \"q\" \\ \n\r\t\u{8}\u{c}\u{1} \u{2028}\u{2029} \u{e9}",
    );
    let expected = format!(
        "\"{}a{}b{} \\\"q\\\" \\\\ \\n\\r\\t\\b\\f{} {}{} \u{e9}\"",
        escape("003c"),
        escape("0026"),
        escape("003e"),
        escape("0001"),
        escape("2028"),
        escape("2029"),
    );
    assert_eq!(text, expected);
}

#[test]
fn floats_are_written_like_go() {
    for (float, expected) in [
        (1.0, "1"),
        (-0.0, "-0"),
        (1.5, "1.5"),
        (123_456_789.125, "123456789.125"),
        (1e20, "100000000000000000000"),
        (1e21, "1e+21"),
        (1.5e300, "1.5e+300"),
        (1e-6, "0.000001"),
        (1e-7, "1e-7"),
        (-2.5e-10, "-2.5e-10"),
        (18_446_744_073_709_551_616.0, "18446744073709552000"),
    ] {
        assert_eq!(go_json_float(float), expected, "{float}");
    }
}

#[test]
fn a_member_is_appended_without_parsing() {
    let sops = json!({"version": "3.13.3"});
    assert_eq!(
        append_member("{\n\t\"a\": 1\n}\n", "sops", &sops.into()),
        "{\n\t\"a\": 1,\n\t\"sops\": {\n\t\t\"version\": \"3.13.3\"\n\t}\n}\n"
    );
    assert_eq!(
        append_member("{}\n", "sops", &Value::Bool(true).into()),
        "{\n\t\"sops\": true\n}\n"
    );
}
