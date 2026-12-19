//! TOML backend (feature `toml`, sops-mini extension: sops cannot read these files).
//!
//! The document is edited with `toml_edit`, which keeps comments and layout: values are replaced by
//! `"ENC[…]"` strings (or back) with their surrounding spaces and comments. TOML dates and times use the
//! `datetime` value type.

use toml_edit::{DocumentMut, Value};

use crate::Error;
use crate::format::Format;
use crate::format::metadata::Metadata;
use crate::format::value_type::ClearValue;
use crate::toml::{metadata, walk};
use crate::tree::structured::{StructuredFormat, Visit};

/// TOML documents.
pub(crate) struct Toml;

impl StructuredFormat for Toml {
    type Document = DocumentMut;
    type Value = Value;

    const FORMAT: Format = Format::Toml;

    fn parse(source: &str) -> Result<DocumentMut, Error> {
        source.parse::<DocumentMut>().map_err(|error| Error::Parse {
            format: Format::Toml,
            line: error
                .span()
                .map(|span| source[..span.start.min(source.len())].matches('\n').count() + 1),
            reason: "syntax error".to_owned(),
        })
    }

    fn take_metadata(document: &mut DocumentMut) -> Result<Metadata, Error> {
        let sops = document.remove("sops").ok_or(Error::NotSops)?;
        metadata::read(&sops)
    }

    fn has_metadata(document: &DocumentMut) -> bool {
        document.contains_key("sops")
    }

    fn walk(document: &mut DocumentMut, visit: &mut Visit<'_, Value>) -> Result<(), Error> {
        walk::walk_table(document.as_table_mut(), &mut Vec::new(), visit)
    }

    fn to_clear(value: &Value) -> Option<ClearValue> {
        walk::to_clear(value)
    }

    fn set_clear(value: &mut Value, clear: &ClearValue, path: &[String]) -> Result<(), Error> {
        replace_keeping_decor(value, walk::from_clear(clear, path)?);
        Ok(())
    }

    fn set_encrypted(value: &mut Value, enc: String) {
        replace_keeping_decor(value, Value::from(enc));
    }

    fn render(document: &DocumentMut) -> String {
        document.to_string()
    }

    fn assemble(values: &str, metadata: &Metadata) -> String {
        let mut text = values.trim_end().to_owned();
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&metadata::render(metadata));
        text
    }
}

/// Replaces a value, keeping the spaces and comments around it.
fn replace_keeping_decor(target: &mut Value, mut replacement: Value) {
    *replacement.decor_mut() = target.decor().clone();
    *target = replacement;
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
