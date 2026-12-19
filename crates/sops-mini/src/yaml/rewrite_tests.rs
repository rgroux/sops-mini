//! Unit tests of `rewrite.rs`: every rendered value must read back to the same value and type.

use super::{Replacement, apply, double_quoted, render_value};
use crate::format::value_type::ClearValue;
use crate::yaml::scanner::scan;

/// Renders `value` under a key at `indent`, scans the result and returns the value read back.
fn read_back(value: &ClearValue, indent: usize) -> ClearValue {
    let rendered = render_value(value, indent, false);
    let source = format!(
        "{}key: {}\nnext: 1\n",
        " ".repeat(indent),
        rendered.as_str()
    );
    let source = if indent > 0 {
        format!("parent:\n{source}")
    } else {
        source
    };
    let document = scan(&source).unwrap_or_else(|error| panic!("{source:?}: {error}"));
    document.scalars[0].value.clone().unwrap()
}

#[test]
fn values_read_back_unchanged() {
    let strings = [
        "hello",
        "true",
        "42",
        "1.0",
        "",
        "a: b",
        " lead",
        "trail ",
        "x # y",
        "line1\nline2\n",
        "line1\nline2",
        "tab\there",
        "élève 🔐",
        "---",
        "- a",
        "null",
        "a\n\nb\n\n",
        " lead\nline\n",
        "ctrl\u{1}x",
        "it's \"quoted\"",
        "-----BEGIN KEY-----\nabc\n-----END KEY-----\n",
    ];
    let mut values: Vec<ClearValue> = strings
        .iter()
        .map(|text| ClearValue::Str((*text).to_owned()))
        .collect();
    values.extend([
        ClearValue::Int(-7),
        ClearValue::Int(9_007_199_254_740_993),
        ClearValue::Float(1e10),
        ClearValue::Float(1.0),
        ClearValue::Float(-0.5),
        ClearValue::Float(1.5e-7),
        ClearValue::Float(f64::INFINITY),
        ClearValue::Bool(true),
    ]);
    for indent in [0, 4] {
        for value in &values {
            assert_eq!(&read_back(value, indent), value, "indent {indent}");
        }
    }
}

#[test]
fn integral_float_keeps_its_type() {
    assert_eq!(
        render_value(&ClearValue::Float(1e10), 0, false).as_str(),
        "10000000000.0"
    );
    assert_eq!(
        render_value(&ClearValue::Float(f64::NAN), 0, false).as_str(),
        ".nan"
    );
}

#[test]
fn block_is_indented_under_its_owner() {
    let rendered = render_value(&ClearValue::Str("a\nb\n".to_owned()), 4, false);
    assert_eq!(rendered.as_str(), "|\n      a\n      b");
}

#[test]
fn replacements_are_applied_in_order() {
    let output = apply(
        "a: x\nb: y\nsops:\n  z\n",
        vec![
            Replacement::new(10..20, ""),
            Replacement::new(3..4, "1"),
            Replacement::new(8..9, "2"),
        ],
    );
    assert_eq!(output.as_str(), "a: 1\nb: 2\n");
}

#[test]
fn double_quoting_escapes() {
    assert_eq!(double_quoted("a\"b\\c\n\u{7}"), "\"a\\\"b\\\\c\\n\\u0007\"");
}

#[test]
fn tab_and_carriage_return_are_escaped() {
    assert_eq!(double_quoted("a\tb\rc"), "\"a\\tb\\rc\"");
}

#[test]
fn multi_line_value_followed_by_text_stays_on_one_line() {
    let rendered = render_value(&ClearValue::Str("a\nb\n".to_owned()), 0, true);
    assert_eq!(rendered.as_str(), "\"a\\nb\\n\"");
}

#[test]
fn overlapping_or_out_of_range_replacements_are_skipped() {
    let output = apply(
        "a: x\nb: y\n",
        vec![
            Replacement::new(3..4, "1"),
            Replacement::new(3..5, "overlapping"),
            Replacement::new(8..99, "out of range"),
        ],
    );
    assert_eq!(output.as_str(), "a: 1\nb: y\n");
}

#[test]
fn a_datetime_is_written_as_a_string() {
    // TOML only: a YAML file never holds one, but the rendering stays valid YAML.
    let value = ClearValue::Datetime("1979-05-27T07:32:00Z".to_owned());
    assert_eq!(
        render_value(&value, 0, false).as_str(),
        "\"1979-05-27T07:32:00Z\""
    );
}
