//! The `sops:` section of a YAML file: read with `yaml_serde`, written in the layout of sops 3.13.3
//! (four-space indentation, wrapped age keys as literal blocks).

use yaml_serde::Value;

use crate::Error;
use crate::format::metadata::{Field, Metadata};

/// Indentation of the `sops` section, as written by sops.
const INDENT: &str = "    ";

/// Parses the text of the top-level `sops:` entry.
pub(crate) fn parse(section: &str) -> Result<Metadata, Error> {
    let document: Value = yaml_serde::from_str(section).map_err(|_| Error::Corrupted {
        path: "sops".to_owned(),
        reason: "not valid YAML".to_owned(),
    })?;
    Metadata::from_value(document.get("sops").unwrap_or(&Value::Null))
}

/// Text of the `sops:` section, ending with a newline.
pub(crate) fn render(metadata: &Metadata) -> String {
    let (one, two, three) = (INDENT, INDENT.repeat(2), INDENT.repeat(3));
    let mut lines = vec!["sops:".to_owned()];
    for (name, field) in metadata.fields() {
        match field {
            Field::Text(text) => lines.push(format!("{one}{name}: {}", scalar(name, text))),
            Field::True => lines.push(format!("{one}{name}: true")),
            Field::Entries(entries) => {
                lines.push(format!("{one}{name}:"));
                for entry in entries {
                    for (index, (key, text)) in entry.into_iter().enumerate() {
                        let lead = if index == 0 { "- " } else { "  " };
                        if text.contains('\n') {
                            // A wrapped age key: a literal block, as sops writes it.
                            lines.push(format!("{two}{lead}{key}: |"));
                            lines.extend(text.lines().map(|line| format!("{three}{line}")));
                        } else {
                            lines.push(format!("{two}{lead}{key}: {}", scalar(key, text)));
                        }
                    }
                }
            }
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// A text field as sops writes it: dates always quoted, `mac` and `version` as they are, other texts
/// plain when that is unambiguous and double-quoted otherwise.
fn scalar(name: &str, text: &str) -> String {
    match name {
        "lastmodified" | "created_at" => format!("\"{text}\""),
        "mac" | "version" => text.to_owned(),
        _ if is_plain(text) => text.to_owned(),
        _ => crate::yaml::rewrite::double_quoted(text),
    }
}

/// Whether YAML reads `text` back as the same string without quotes.
fn is_plain(text: &str) -> bool {
    text.chars()
        .all(|character| character.is_ascii_alphanumeric() || "_-./:@+=".contains(character))
        && text.starts_with(|character: char| character.is_ascii_alphanumeric() || character == '_')
        // Text that YAML would read as another type stays quoted.
        && !matches!(text, "true" | "false" | "null")
        && text.parse::<f64>().is_err()
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
