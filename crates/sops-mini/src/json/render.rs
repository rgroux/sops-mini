//! JSON text as sops writes it (Go `encoding/json` with tab indentation): the output of sops-mini is
//! then identical to the output of sops, for encrypted and decrypted files.

use std::fmt::Write as _;

use serde_json::Value;

use crate::format::value_type::format_float;
use crate::json::node::{Node, Object};

/// Text of a document (a top-level object), ending with a newline.
pub(crate) fn render(document: &Object) -> String {
    let mut text = String::new();
    write_object(&mut text, document, 0);
    text.push('\n');
    text
}

/// Adds a last member to an object written by [`render`], without parsing it again: the closing `}`
/// becomes `,` and the new member, written at the first level.
pub(crate) fn append_member(object: &str, key: &str, value: &Node) -> String {
    let body = object.trim_end();
    let body = body.strip_suffix('}').unwrap_or(body).trim_end();
    let mut text = body.to_owned();
    // `{` alone means an empty object: no comma before the first member.
    text.push_str(if text.ends_with('{') { "\n" } else { ",\n" });
    indent(&mut text, 1);
    write_string(&mut text, key);
    text.push_str(": ");
    write_value(&mut text, value, 1);
    text.push_str("\n}\n");
    text
}

fn write_value(out: &mut String, node: &Node, depth: usize) {
    match node {
        Node::Scalar(value) => write_scalar(out, value),
        Node::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push_str(if index == 0 { "\n" } else { ",\n" });
                indent(out, depth + 1);
                write_value(out, item, depth + 1);
            }
            out.push('\n');
            indent(out, depth);
            out.push(']');
        }
        Node::Object(object) => write_object(out, object, depth),
    }
}

fn write_scalar(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        // As in sops (Go), a number that is not a 64-bit signed integer is a 64-bit float, even an
        // integer above `i64::MAX`. Without `arbitrary_precision`, `as_f64` always gives one.
        Value::Number(number) => match number.as_i64() {
            Some(integer) => out.push_str(&integer.to_string()),
            None => out.push_str(
                &number
                    .as_f64()
                    .map_or_else(|| number.to_string(), go_json_float),
            ),
        },
        Value::String(text) => write_string(out, text),
        // Never in a scalar node.
        Value::Array(_) | Value::Object(_) => {}
    }
}

fn write_object(out: &mut String, object: &Object, depth: usize) {
    if object.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push('{');
    for (index, (key, item)) in object.iter().enumerate() {
        out.push_str(if index == 0 { "\n" } else { ",\n" });
        indent(out, depth + 1);
        write_string(out, key);
        out.push_str(": ");
        write_value(out, item, depth + 1);
    }
    out.push('\n');
    indent(out, depth);
    out.push('}');
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push('\t');
    }
}

/// A float as Go `encoding/json` writes it: plain decimal between 1e-6 and 1e21, exponent outside
/// (`1e+21`, `1e-7`), always the shortest text that reads back the same number.
pub(super) fn go_json_float(float: f64) -> String {
    let magnitude = float.abs();
    if magnitude != 0.0 && !(1e-6..1e21).contains(&magnitude) {
        // Rust writes `1e21` / `1e-7`; Go writes `1e+21` / `1e-7` (its `e-07` is shortened to `e-7`).
        let text = format!("{float:e}");
        match text.split_once('e') {
            Some((mantissa, exponent)) if !exponent.starts_with('-') => {
                format!("{mantissa}e+{exponent}")
            }
            _ => text,
        }
    } else {
        format_float(float)
    }
}

/// A JSON string as Go `encoding/json` writes it: HTML-sensitive characters and the JavaScript line
/// separators are escaped as `\u` sequences, other non-ASCII characters are written as they are.
pub(super) fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => push_unicode_escape(out, character),
            control if u32::from(control) < 0x20 => push_unicode_escape(out, control),
            other => out.push(other),
        }
    }
    out.push('"');
}

/// `\u` and four lower-case hexadecimal digits, as Go writes them (only used for characters below
/// U+10000).
fn push_unicode_escape(out: &mut String, character: char) {
    // Writing to a `String` cannot fail.
    let _ = write!(out, "\\u{:04x}", u32::from(character));
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
