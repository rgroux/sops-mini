//! JSON backend (feature `json`), compatible with sops in both directions.
//!
//! JSON has no comments: like sops, the document is parsed and written again in the layout of sops
//! (`render.rs`), keys in document order and the `sops` object last.

use serde_json::{Map, Value};

use crate::Error;
use crate::format::Format;
use crate::format::metadata::Metadata;
use crate::format::value_type::ClearValue;
use crate::json::{metadata, render, walk};
use crate::tree::structured::{StructuredFormat, Visit};

/// JSON documents.
pub(crate) struct Json;

impl StructuredFormat for Json {
    type Document = Map<String, Value>;
    type Value = Value;

    const FORMAT: Format = Format::Json;

    fn parse(source: &str) -> Result<Map<String, Value>, Error> {
        parse(source)
    }

    fn take_metadata(document: &mut Map<String, Value>) -> Result<Metadata, Error> {
        // `shift_remove` keeps the order of the other keys.
        let sops = document.shift_remove("sops").ok_or(Error::NotSops)?;
        metadata::read(&sops)
    }

    fn has_metadata(document: &Map<String, Value>) -> bool {
        document.contains_key("sops")
    }

    fn walk(document: &mut Map<String, Value>, visit: &mut Visit<'_, Value>) -> Result<(), Error> {
        walk::walk_object(document, &mut Vec::new(), visit)
    }

    fn to_clear(value: &Value) -> Option<ClearValue> {
        walk::to_clear(value)
    }

    fn set_clear(value: &mut Value, clear: &ClearValue, path: &[String]) -> Result<(), Error> {
        *value = walk::from_clear(clear, path)?;
        Ok(())
    }

    fn set_encrypted(value: &mut Value, enc: String) {
        *value = Value::String(enc);
    }

    fn render(document: &Map<String, Value>) -> String {
        render::render(document)
    }

    fn assemble(values: &str, metadata: &Metadata) -> String {
        render::append_member(values, "sops", &metadata::to_value(metadata))
    }
}

/// Parses a JSON document, which must be an object as sops requires; errors give the line, never the
/// text. Also used for the envelope of binary files.
pub(crate) fn parse(source: &str) -> Result<Map<String, Value>, Error> {
    let value: Value = serde_json::from_str(source).map_err(|error| Error::Parse {
        format: Format::Json,
        line: Some(error.line()),
        reason: "syntax error".to_owned(),
    })?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(Error::Parse {
            format: Format::Json,
            line: None,
            reason: "the top level must be an object (`{…}`), as sops requires".to_owned(),
        }),
    }
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
