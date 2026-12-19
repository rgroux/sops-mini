//! `set` and `unset` on a clear document: one value is set or removed, the rest of the document (its
//! comments and layout, for YAML and TOML) is kept.

mod json;
mod toml;
mod yaml;

use sops_mini::Format;
use zeroize::Zeroizing;

use crate::key_path::{KeyPath, Step};

/// What to do at the end of the path.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Change {
    /// Set the value (a string, or any JSON value with `--json`); missing maps on the way are created.
    Set(serde_json::Value),
    /// Remove the key or the list item.
    Unset,
}

/// Applies a change to a clear document.
pub(crate) fn apply(
    clear: &str,
    format: Format,
    path: &KeyPath,
    change: &Change,
) -> Result<Zeroizing<String>, String> {
    let edited = match format {
        Format::Yaml => yaml::apply(clear, path, change)?,
        Format::Json => json::apply(clear, path, change)?,
        Format::Toml => toml::apply(clear, path, change)?,
        Format::Binary => {
            return Err(
                "a binary file holds one value: use `edit` (or `encrypt` again)".to_owned(),
            );
        }
        _ => return Err(format!("{} files are not supported", format.name())),
    };
    Ok(Zeroizing::new(edited))
}

/// The first `count` steps of a path, for messages.
fn prefix(steps: &[Step], count: usize) -> String {
    KeyPath {
        steps: steps[..count].to_vec(),
    }
    .to_string()
}

fn not_found(steps: &[Step], count: usize) -> String {
    format!("{}: not found", prefix(steps, count))
}

fn not_a_map(steps: &[Step], count: usize) -> String {
    format!("{}: not a map", prefix(steps, count))
}

fn not_a_list(steps: &[Step], count: usize) -> String {
    format!("{}: not a list", prefix(steps, count))
}

/// The value to write for the steps left: maps for each key (a list cannot be created).
fn nested(
    steps: &[Step],
    done: usize,
    value: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut result = value.clone();
    for (position, step) in steps.iter().enumerate().skip(done).rev() {
        match step {
            Step::Key(key) => {
                let mut map = serde_json::Map::new();
                map.insert(key.clone(), result);
                result = serde_json::Value::Object(map);
            }
            // The list to index does not exist.
            Step::Index(_) => return Err(not_found(steps, position)),
        }
    }
    Ok(result)
}
