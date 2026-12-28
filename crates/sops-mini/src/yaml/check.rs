//! Comparison of the scan with the document read by `yaml_serde`: same values, under the same keys, in
//! the same order.
//!
//! The scanner decides which bytes are a value. If it ever cut the text differently from a YAML parser,
//! a part of a secret could stay in clear, or come back changed after decryption: such a document is
//! refused instead.

use yaml_serde::Value;

use super::document::{Document, ScalarNode};
use super::number;
use super::scalar::{from_value, unsupported};
use crate::Error;

/// Checks that `parsed` is a map that holds exactly the scalars of `document`. Nulls are left out: the scan does not
/// list the implicit ones.
pub(super) fn same_values(document: &Document, parsed: &Value) -> Result<(), Error> {
    if !parsed.is_mapping() {
        return Err(differs(1));
    }
    let mut scalars = document
        .scalars
        .iter()
        .filter(|scalar| scalar.value.is_some());
    walk(parsed, &mut Vec::new(), &mut scalars)?;
    match scalars.next() {
        None => Ok(()),
        Some(extra) => Err(differs(extra.line)),
    }
}

fn walk<'d>(
    value: &'d Value,
    path: &mut Vec<&'d Value>,
    scalars: &mut dyn Iterator<Item = &ScalarNode>,
) -> Result<(), Error> {
    match value {
        Value::Null => Ok(()),
        Value::Sequence(items) => items.iter().try_for_each(|item| walk(item, path, scalars)),
        Value::Mapping(entries) => entries.iter().try_for_each(|(key, item)| {
            path.push(key);
            walk(item, path, scalars)?;
            path.pop();
            Ok(())
        }),
        scalar => {
            let Some(found) = scalars.next() else {
                return Err(differs(1));
            };
            if same_path(&found.path, path) && same_scalar(found, scalar)? {
                Ok(())
            } else {
                Err(differs(found.line))
            }
        }
    }
}

/// The scan keeps the text of a key that is not a string (`8080:`, `true:`): it has no other form to
/// compare.
fn same_path(found: &[String], parsed: &[&Value]) -> bool {
    found.len() == parsed.len()
        && found.iter().zip(parsed).all(|(found, parsed)| {
            parsed
                .as_str()
                .is_none_or(|parsed| parsed == found.as_str())
        })
}

fn same_scalar(found: &ScalarNode, parsed: &Value) -> Result<bool, Error> {
    let parsed = match parsed.as_str() {
        Some(text) if found.sops_number => number::read(text),
        _ => from_value(parsed.clone(), found.line)?,
    };
    // By type and text: `.nan` is not equal to itself.
    Ok(match (&found.value, &parsed) {
        (Some(found), Some(parsed)) => {
            found.value_type() == parsed.value_type()
                && found.to_plaintext() == parsed.to_plaintext()
        }
        _ => false,
    })
}

fn differs(line: usize) -> Error {
    unsupported("a value or a key that YAML parsers read differently", line)
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
