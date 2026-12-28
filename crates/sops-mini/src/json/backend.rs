//! JSON backend (feature `json`), compatible with sops in both directions.
//!
//! JSON has no comments: like sops, the document is parsed and written again in the layout of sops
//! (`render.rs`), keys in document order and the `sops` object last.

use serde_json::Value;

use crate::Error;
use crate::format::Format;
use crate::format::metadata::Metadata;
use crate::format::value_type::ClearValue;
use crate::json::node::{Node, Object, take};
use crate::json::{metadata, render, walk};
use crate::tree::structured::{StructuredFormat, Visit};

/// JSON documents.
pub(crate) struct Json;

impl StructuredFormat for Json {
    type Document = Object;
    type Value = Value;

    const FORMAT: Format = Format::Json;

    fn parse(source: &str) -> Result<Object, Error> {
        parse(source)
    }

    fn take_metadata(document: &mut Object) -> Result<Metadata, Error> {
        let sops = take(document, "sops").ok_or(Error::NotSops)?;
        metadata::read(&sops.into())
    }

    fn has_metadata(document: &Object) -> bool {
        document.iter().any(|(key, _)| key == "sops")
    }

    fn walk(document: &mut Object, visit: &mut Visit<'_, Value>) -> Result<(), Error> {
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

    fn render(document: &Object) -> String {
        render::render(document)
    }

    fn assemble(values: &str, metadata: &Metadata) -> String {
        render::append_member(values, "sops", &metadata::to_value(metadata).into())
    }
}

/// Parses a JSON document, which must be an object as sops requires; errors give the line, never the
/// text. Also used for the envelope of binary files.
pub(crate) fn parse(source: &str) -> Result<Object, Error> {
    let document: Node = serde_json::from_str(source).map_err(|error| Error::Parse {
        format: Format::Json,
        line: Some(error.line()),
        reason: "syntax error".to_owned(),
    })?;
    match document {
        Node::Object(object) => Ok(object),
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
