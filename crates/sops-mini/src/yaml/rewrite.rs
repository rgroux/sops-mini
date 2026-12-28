//! In-place rewriting: replaces byte ranges of the source and renders clear values as YAML.

use std::fmt::Write as _;
use std::ops::Range;

use yaml_serde::Value;
use zeroize::Zeroizing;

use super::resolve;
use super::scanner::UNICODE_BREAKS;
use crate::format::value_type::{ClearValue, format_float};

/// Text to put in place of a byte range of the source.
#[derive(Debug)]
pub(crate) struct Replacement {
    pub(crate) range: Range<usize>,
    /// May hold clear values: zeroized on drop.
    pub(crate) text: Zeroizing<String>,
}

impl Replacement {
    pub(crate) fn new(range: Range<usize>, text: impl Into<String>) -> Self {
        Self {
            range,
            text: Zeroizing::new(text.into()),
        }
    }
}

/// Applies non-overlapping replacements to `source`.
pub(crate) fn apply(source: &str, mut replacements: Vec<Replacement>) -> Zeroizing<String> {
    replacements.sort_by_key(|replacement| replacement.range.start);
    let mut output = Zeroizing::new(String::with_capacity(source.len()));
    let mut copied = 0;
    for replacement in &replacements {
        // Spans of values and comments never overlap; an overlapping range is skipped rather than
        // risking a panic on malformed input.
        if replacement.range.start < copied || replacement.range.end > source.len() {
            continue;
        }
        output.push_str(&source[copied..replacement.range.start]);
        output.push_str(&replacement.text);
        copied = replacement.range.end;
    }
    output.push_str(&source[copied..]);
    output
}

/// Renders a clear value as a YAML scalar that reads back to the same value and type.
///
/// `owner_indent` is the column of the key or `-` owning the value: block scalars are indented
/// relative to it. With `single_line` (text follows the value on its line, such as a comment), a
/// multi-line string is double-quoted instead of written as a block.
pub(crate) fn render_value(
    value: &ClearValue,
    owner_indent: usize,
    single_line: bool,
) -> Zeroizing<String> {
    Zeroizing::new(match value {
        ClearValue::Str(text) if single_line && text.contains('\n') => double_quoted(text),
        // Written as an escape sequence: as it is, it would end the line.
        ClearValue::Str(text) if text.contains(UNICODE_BREAKS) => double_quoted(text),
        ClearValue::Str(text) => render_string(text, owner_indent),
        ClearValue::Int(number) => number.to_string(),
        ClearValue::Float(number) => render_float(*number),
        ClearValue::Bool(flag) => flag.to_string(),
        // Plain, as sops writes it: between quotes, it would be a string.
        ClearValue::Time(text) => text.clone(),
        // Only TOML files use this type; refused before rendering by the YAML decryption.
        ClearValue::Datetime(text) => double_quoted(text),
    })
}

/// A float written so that YAML reads it back as a float (an integral value gets `.0`).
fn render_float(number: f64) -> String {
    if number.is_nan() {
        ".nan".to_owned()
    } else if number.is_infinite() {
        if number > 0.0 { ".inf" } else { "-.inf" }.to_owned()
    } else {
        let text = format_float(number);
        if text.contains(['.', 'e', 'E']) {
            text
        } else {
            format!("{text}.0")
        }
    }
}

/// Lets `yaml_serde` choose quoting or a literal block, then indents a block under its owner.
fn render_string(text: &str, owner_indent: usize) -> String {
    let rendered =
        Zeroizing::new(yaml_serde::to_string(&Value::String(text.to_owned())).unwrap_or_default());
    let rendered = rendered.strip_suffix('\n').unwrap_or(&rendered);
    // Quoted: without quotes, sops would read a number (`0644`) or a date (`2020-01-01`).
    if resolve::read(rendered).is_some() {
        return double_quoted(text);
    }
    if !rendered.is_empty() && !rendered.contains('\n') {
        return rendered.to_owned();
    }
    let mut lines = rendered.split('\n');
    let header = lines.next().unwrap_or_default();
    // A failed rendering, or anything else than a block (a quoted string folded on several lines),
    // is written on one line.
    if !header.starts_with(['|', '>']) {
        return double_quoted(text);
    }
    let indent = " ".repeat(owner_indent);
    let mut block = header.to_owned();
    for line in lines {
        block.push('\n');
        if !line.is_empty() {
            block.push_str(&indent);
            block.push_str(line);
        }
    }
    block
}

/// A double-quoted YAML string on one line.
pub(crate) fn double_quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            control if control.is_control() || UNICODE_BREAKS.contains(&control) => {
                // Writing to a String cannot fail.
                let _ = write!(quoted, "\\u{:04X}", u32::from(control));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;
