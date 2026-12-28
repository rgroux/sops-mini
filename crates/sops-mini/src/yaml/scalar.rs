//! Reading one scalar token: where it ends on its line, and its value.
//!
//! Locating tokens is done here; decoding the value (escapes, number and boolean rules) is delegated
//! to `yaml_serde`, so that sops-mini and the YAML specification never disagree on a value.

use yaml_serde::Value;

use super::resolve;
use crate::Error;
use crate::format::Format;
use crate::format::value_type::ClearValue;

/// The blanks of YAML. Other Unicode spaces, such as a no-break space, are part of the values.
pub(super) const BLANKS: [char; 2] = [' ', '\t'];

/// A token found on a line: its end (byte offset in the line) and where a trailing comment starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Token {
    pub(super) end: usize,
    /// Offset of `#` of a trailing comment, if any.
    pub(super) comment: Option<usize>,
}

/// Finds the end of a double-quoted token starting at `start` (on `"`).
pub(super) fn double_quoted_end(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}

/// Finds the end of a single-quoted token starting at `start` (on `'`); `''` is an escaped quote.
pub(super) fn single_quoted_end(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\'' {
            if bytes.get(index + 1) == Some(&b'\'') {
                index += 2;
                continue;
            }
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

/// Finds the end of a plain token starting at `start`: the line end or a ` #` comment.
pub(super) fn plain_token(line: &str, start: usize) -> Token {
    let comment = comment_start(line, start);
    let token = &line[start..comment.unwrap_or(line.len())];
    let end = start + token.trim_end_matches(BLANKS).len();
    Token { end, comment }
}

/// Position of a comment (`#` preceded by a space or tab) at or after `from`.
pub(super) fn comment_start(line: &str, from: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    (from..bytes.len()).find(|&index| {
        bytes[index] == b'#' && (index == 0 || matches!(bytes[index - 1], b' ' | b'\t'))
    })
}

/// After a quoted token or a block header: only blanks and an optional comment may follow.
pub(super) fn rest_of_line(
    line: &str,
    from: usize,
    line_number: usize,
) -> Result<Option<usize>, Error> {
    let rest = &line[from..];
    let trimmed = rest.trim_start_matches(BLANKS);
    if trimmed.is_empty() {
        Ok(None)
    } else if trimmed.starts_with('#') && trimmed.len() < rest.len() {
        Ok(Some(from + rest.len() - trimmed.len()))
    } else {
        Err(syntax(line_number, "unexpected text after a value"))
    }
}

/// Decodes a scalar token with `yaml_serde`. `None` means null.
pub(super) fn decode(token: &str, line_number: usize) -> Result<Option<ClearValue>, Error> {
    let value: Value =
        yaml_serde::from_str(token).map_err(|_| syntax(line_number, "invalid scalar value"))?;
    from_value(value, line_number)
}

/// Whether a plain key is a string for sops, which accepts no other key.
pub(super) fn is_string_key(key: &str) -> bool {
    resolve::read(key).is_none() && matches!(yaml_serde::from_str(key), Ok(Value::String(_)))
}

/// Decodes a block scalar: its header and content lines, re-read under a dummy key so that
/// `yaml_serde` applies the indentation and chomping rules.
pub(super) fn decode_block(
    header: &str,
    content: &str,
    line_number: usize,
) -> Result<ClearValue, Error> {
    let snippet = format!("v: {header}\n{content}");
    let value: Value =
        yaml_serde::from_str(&snippet).map_err(|_| syntax(line_number, "invalid block scalar"))?;
    match value
        .get("v")
        .cloned()
        .map(|value| from_value(value, line_number))
    {
        Some(Ok(Some(value @ ClearValue::Str(_)))) => Ok(value),
        _ => Err(syntax(line_number, "invalid block scalar")),
    }
}

/// Decodes a quoted key.
pub(super) fn decode_key(token: &str, line_number: usize) -> Result<String, Error> {
    yaml_serde::from_str(token).map_err(|_| syntax(line_number, "invalid key"))
}

pub(super) fn from_value(value: Value, line_number: usize) -> Result<Option<ClearValue>, Error> {
    match value {
        Value::Null => Ok(None),
        Value::Bool(flag) => Ok(Some(ClearValue::Bool(flag))),
        Value::String(text) => Ok(Some(ClearValue::Str(text))),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Ok(Some(ClearValue::Int(i128::from(integer))))
            } else if let Some(integer) = number.as_u64() {
                Ok(Some(ClearValue::Int(i128::from(integer))))
            } else {
                number
                    .as_f64()
                    .map(|float| Some(ClearValue::Float(float)))
                    .ok_or_else(|| syntax(line_number, "invalid number"))
            }
        }
        Value::Tagged(_) => Err(Error::Unsupported {
            what: format!("YAML tag (line {line_number})"),
        }),
        Value::Sequence(_) | Value::Mapping(_) => Err(syntax(
            line_number,
            "a collection where a scalar was expected",
        )),
    }
}

/// A syntax error at a line; the reason never quotes the document.
pub(super) fn syntax(line: usize, reason: &str) -> Error {
    Error::Parse {
        format: Format::Yaml,
        line: Some(line),
        reason: reason.to_owned(),
    }
}

/// A construct outside the supported YAML subset.
pub(super) fn unsupported(what: &str, line: usize) -> Error {
    Error::Unsupported {
        what: format!("{what} (line {line})"),
    }
}

#[cfg(test)]
#[path = "scalar_tests.rs"]
mod tests;
