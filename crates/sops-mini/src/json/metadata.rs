//! The `sops` object of a JSON file: read through the shared metadata reader, written in the order of
//! sops.

use serde_json::{Map, Value};

use crate::Error;
use crate::format::metadata::{Field, Metadata};

/// Reads the `sops` object.
pub(crate) fn read(sops: &Value) -> Result<Metadata, Error> {
    // Both values are serde values: the conversion keeps every field and type.
    let value = yaml_serde::to_value(sops).map_err(|_| Error::Corrupted {
        path: "sops".to_owned(),
        reason: "not a valid object".to_owned(),
    })?;
    Metadata::from_value(&value)
}

/// The `sops` object.
pub(crate) fn to_value(metadata: &Metadata) -> Value {
    let fields = metadata.fields().into_iter().map(|(name, field)| {
        let value = match field {
            Field::Text(text) => Value::from(text),
            Field::True => Value::Bool(true),
            Field::Entries(entries) => entries
                .into_iter()
                .map(|entry| {
                    let object: Map<String, Value> = entry
                        .into_iter()
                        .map(|(key, text)| (key.to_owned(), Value::from(text)))
                        .collect();
                    Value::Object(object)
                })
                .collect(),
        };
        (name.to_owned(), value)
    });
    Value::Object(fields.collect())
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
