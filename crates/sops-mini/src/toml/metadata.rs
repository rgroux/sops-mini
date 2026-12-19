//! The `[sops]` table of a TOML file: read through the YAML metadata reader, written as TOML.

use toml_edit::{Item, Value as TomlValue};
use yaml_serde::{Mapping, Value};

use crate::Error;
use crate::format::metadata::{Field, Metadata};

/// Reads the `[sops]` table.
pub(super) fn read(sops: &Item) -> Result<Metadata, Error> {
    Metadata::from_value(&item_to_value(sops))
}

/// Converts a TOML item to the generic value read by [`Metadata::from_value`].
fn item_to_value(item: &Item) -> Value {
    match item {
        Item::None => Value::Null,
        Item::Value(value) => value_to_value(value),
        Item::Table(table) => Value::Mapping(
            table
                .iter()
                .map(|(key, item)| (Value::String(key.to_owned()), item_to_value(item)))
                .collect::<Mapping>(),
        ),
        Item::ArrayOfTables(tables) => Value::Sequence(
            tables
                .iter()
                .map(|table| {
                    Value::Mapping(
                        table
                            .iter()
                            .map(|(key, item)| (Value::String(key.to_owned()), item_to_value(item)))
                            .collect(),
                    )
                })
                .collect(),
        ),
    }
}

fn value_to_value(value: &TomlValue) -> Value {
    match value {
        TomlValue::String(text) => Value::String(text.value().clone()),
        TomlValue::Integer(number) => Value::from(*number.value()),
        TomlValue::Float(number) => Value::from(*number.value()),
        TomlValue::Boolean(flag) => Value::Bool(*flag.value()),
        TomlValue::Datetime(datetime) => Value::String(datetime.value().to_string()),
        TomlValue::Array(items) => Value::Sequence(items.iter().map(value_to_value).collect()),
        TomlValue::InlineTable(table) => Value::Mapping(
            table
                .iter()
                .map(|(key, value)| (Value::String(key.to_owned()), value_to_value(value)))
                .collect(),
        ),
    }
}

/// Text of the `[sops]` table, with the fields of the YAML section: plain fields first, then one
/// `[[sops.age]]` / `[[sops.hc_vault]]` table per key entry, as TOML requires.
pub(super) fn render(metadata: &Metadata) -> String {
    let fields = metadata.fields();
    let mut lines = vec!["[sops]".to_owned()];
    for (name, field) in &fields {
        match field {
            Field::Text(text) => lines.push(format!("{name} = {}", string(text))),
            Field::True => lines.push(format!("{name} = true")),
            Field::Entries(_) => {}
        }
    }
    for (name, field) in &fields {
        let Field::Entries(entries) = field else {
            continue;
        };
        for entry in entries {
            lines.push(String::new());
            lines.push(format!("[[sops.{name}]]"));
            for (key, text) in entry {
                if text.contains('\n') {
                    // A wrapped age key never contains `'`: a literal string keeps it verbatim.
                    lines.push(format!("{key} = '''\n{}'''", ensure_newline(text)));
                } else {
                    lines.push(format!("{key} = {}", string(text)));
                }
            }
        }
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// A TOML basic string, escaped by `toml_edit`.
fn string(text: &str) -> String {
    TomlValue::from(text).to_string().trim().to_owned()
}

fn ensure_newline(text: &str) -> String {
    if text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
