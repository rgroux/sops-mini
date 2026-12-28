//! YAML backend, compatible with sops in both directions.
//!
//! The text is never rebuilt from a tree: the scanner locates every value and comment, and encryption
//! or decryption replaces those spans in place, so comments, blank lines and layout stay as written.
//! Comments are never encrypted; those that sops encrypted are decrypted (`comments.rs`). The `sops`
//! section is the last top-level entry.

use std::ops::Range;

use crate::crypto::data_key::DataKey;
use crate::crypto::mac::Mac;
use crate::format::Format;
use crate::format::enc_value;
use crate::format::metadata::Metadata;
use crate::format::rules::EncryptionRules;
use crate::format::value_type::ClearValue;
use crate::keys::open::open_data_key;
use crate::tree::backend::{Backend, OpenedFile, into_bytes, text};
use crate::tree::value::{Opened, corrupted, open_value, seal_value, verify_mac};
use crate::yaml::comments::{decrypt_comments, open_comment_item};
use crate::yaml::document::{Document, ScalarNode, ScalarStyle};
use crate::yaml::metadata;
use crate::yaml::rewrite::{self, Replacement};
use crate::yaml::scalar::unsupported;
use crate::yaml::scanner::{scan, without_bom};
use crate::yaml::timestamp;
use crate::{Error, Identities};

/// YAML documents.
pub(crate) struct Yaml;

impl Backend for Yaml {
    fn open(source: &str, identities: &Identities) -> Result<OpenedFile, Error> {
        let document = scan(source)?;
        let sops_section = document.sops.clone().ok_or(Error::NotSops)?;
        let metadata = metadata::parse(&source[sops_section.clone()])?;
        let data_key = open_data_key(&metadata, identities)?;

        let open = |reading| {
            open_values(
                source,
                &document,
                &sops_section,
                &metadata,
                &data_key,
                reading,
            )
        };
        let (sops_mac, mut replacements) = open(Reading::Sops)?;
        let mut mac = verify_mac(sops_mac.clone(), &metadata, &data_key);
        if mac == Err(Error::MacMismatch) && document.scalars.iter().any(|scalar| scalar.sops_only)
        {
            let (text_mac, text_replacements) = open(Reading::AsText)?;
            verify_mac(text_mac, &metadata, &data_key)?;
            // The MAC that sops expects, if the file is written again.
            mac = Ok(sops_mac.finish());
            replacements = text_replacements;
        }
        let mac = mac?;
        replacements.push(Replacement::new(sops_section.clone(), ""));
        let mut clear = rewrite::apply(source, replacements);
        // A file without data (written for an empty document) decrypts to `{}`, like `sops decrypt`:
        // an empty text is not a YAML map.
        if !has_content(&clear) {
            if !clear.is_empty() && !clear.ends_with('\n') {
                clear.push('\n');
            }
            clear.push_str("{}\n");
        }
        Ok(OpenedFile {
            data_key,
            metadata,
            encrypted_values: format!(
                "{}{}",
                &source[..sops_section.start],
                &source[sops_section.end..]
            ),
            clear: into_bytes(clear),
            mac,
        })
    }

    fn encrypt_values(
        clear: &[u8],
        data_key: &DataKey,
        rules: &EncryptionRules,
    ) -> Result<(String, String), Error> {
        let clear = text(clear, Format::Yaml)?;
        let document = scan(clear)?;
        if document.sops.is_some() {
            return Err(Error::AlreadyEncrypted);
        }
        if let Some(line) = document.non_string_key {
            return Err(unsupported(
                "key that is not a string, which sops refuses: write it between quotes",
                line,
            ));
        }
        // Comments stay clear: this one would be taken for a comment that sops encrypted.
        let is_encrypted = |span: &Range<usize>| enc_value::is_encrypted(&clear[span.clone()]);
        if let Some(comment) = document
            .comments
            .iter()
            .find(|comment| is_encrypted(&comment.span))
        {
            return Err(unsupported("comment starting with `ENC[`", comment.line));
        }
        let mut mac = Mac::new(rules.mac_only_encrypted);
        let mut replacements = Vec::new();
        // Like sops, which writes no byte order mark.
        let bom = clear.len() - without_bom(clear).len();
        replacements.push(Replacement::new(0..bom, ""));
        // An empty document is written by sops as its `sops` section alone: `{}` followed by
        // `sops:` would not be YAML.
        if let Some(line) = &document.empty_root {
            replacements.push(Replacement::new(line.clone(), ""));
        }
        for scalar in &document.scalars {
            let Some(value) = &scalar.value else {
                continue;
            };
            let sealed = seal_value(&scalar.path, value, data_key, rules, &mut mac)?;
            let mut enc = match sealed {
                Some(enc) => enc,
                // Left as it is, a block that ends the document without an end of line would get one
                // from the `sops` section that follows, and the value with it: written on one line.
                None if scalar.style == ScalarStyle::Block && !clear.ends_with('\n') => {
                    rewrite::render_value(value, scalar.owner_indent, true).to_string()
                }
                None => continue,
            };
            // A block scalar becomes one line: a comment on its header line is kept after the value.
            if scalar.style == ScalarStyle::Block
                && let Some(comment) = header_comment(&clear[scalar.span.clone()])
            {
                enc.push(' ');
                enc.push_str(comment);
            }
            replacements.push(Replacement::new(scalar.span.clone(), enc));
        }
        // The values are encrypted: the text needs no wiping.
        let values = rewrite::apply(clear, replacements).to_string();
        Ok((values, mac.finish()))
    }

    fn assemble(values: &str, metadata: &Metadata) -> String {
        let mut text = values.to_owned();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&metadata::render(metadata));
        text
    }

    fn metadata(source: &str) -> Result<Metadata, Error> {
        let section = scan(source)?.sops.ok_or(Error::NotSops)?;
        metadata::parse(&source[section])
    }
}

/// How the clear numbers and dates that `yaml_serde` takes for strings (`0644`, `2020-01-01`) enter the
/// MAC.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Sops,
    /// As their text: files written by sops-mini before 0.2.7.
    AsText,
}

/// Decrypts the values and the comments of a file: its MAC, and the replacements that make it clear.
fn open_values(
    source: &str,
    document: &Document,
    sops_section: &Range<usize>,
    metadata: &Metadata,
    data_key: &DataKey,
    reading: Reading,
) -> Result<(Mac, Vec<Replacement>), Error> {
    let mut mac = Mac::new(metadata.rules.mac_only_encrypted);
    let mut replacements = Vec::new();
    for scalar in data_scalars(document) {
        let Some(value) = &scalar.value else {
            continue;
        };
        let text;
        let value = if scalar.sops_only && reading == Reading::AsText {
            text = ClearValue::Str(source[scalar.span.clone()].to_owned());
            &text
        } else {
            value
        };
        let path = &scalar.path;
        match open_value(path, value, data_key, &metadata.rules, &mut mac)? {
            Opened::Unchanged => {}
            Opened::Decrypted(ClearValue::Datetime(_)) => {
                return Err(corrupted(path, "datetime type in a YAML file"));
            }
            // Written without quotes: only the text of a date may be.
            Opened::Decrypted(ClearValue::Time(ref text))
                if timestamp::read(text).as_ref() != Some(text) =>
            {
                return Err(corrupted(path, "decrypted text is not a date"));
            }
            Opened::Decrypted(clear) => {
                // A comment after the value must stay on the value's line.
                let rest_of_line = source[scalar.span.end..].lines().next().unwrap_or_default();
                let single_line = !rest_of_line.trim().is_empty();
                let text = rewrite::render_value(&clear, scalar.owner_indent, single_line);
                replacements.push(Replacement::new(scalar.span.clone(), text.as_str()));
            }
            Opened::Comment(enc) => {
                replacements.push(open_comment_item(source, scalar, &enc, data_key)?);
            }
        }
    }
    replacements.extend(decrypt_comments(source, document, sops_section, data_key)?);
    Ok((mac, replacements))
}

/// Whether a text holds anything but blank lines, comments and a `---` marker.
fn has_content(text: &str) -> bool {
    text.lines().map(str::trim).any(|line| {
        !(line.is_empty() || line.starts_with('#') || line == "---" || line.starts_with("--- "))
    })
}

/// Data values of the document, in order: everything outside the `sops` section.
fn data_scalars(document: &Document) -> impl Iterator<Item = &ScalarNode> {
    let sops = document.sops.clone();
    document
        .scalars
        .iter()
        .filter(move |scalar| !inside(&scalar.span, sops.as_ref()))
}

/// Whether `span` lies inside `section`.
pub(super) fn inside(span: &Range<usize>, section: Option<&Range<usize>>) -> bool {
    section.is_some_and(|section| section.start <= span.start && span.end <= section.end)
}

/// The comment of the header line of a block scalar (`| # comment`), if any.
fn header_comment(block: &str) -> Option<&str> {
    let header = block.lines().next()?;
    let bytes = header.as_bytes();
    let hash = (1..bytes.len())
        .find(|&index| bytes[index] == b'#' && matches!(bytes[index - 1], b' ' | b'\t'))?;
    Some(&header[hash..])
}

#[cfg(test)]
#[path = "backend_tests.rs"]
mod tests;
