//! The backend of the formats that are parsed into a tree and written back (TOML, JSON).
//!
//! Opening and encrypting work the same way for both: parse, take the `sops` section out, visit every
//! value in document order, decrypt or encrypt it (`value.rs`), write the document again. A format only
//! says how to do each of these steps with its own library.

use crate::crypto::data_key::DataKey;
use crate::crypto::mac::Mac;
use crate::format::Format;
use crate::format::metadata::Metadata;
use crate::format::rules::EncryptionRules;
use crate::format::value_type::ClearValue;
use crate::keys::open::open_data_key;
use crate::tree::backend::{Backend, OpenedFile, text};
use crate::tree::value::{Opened, corrupted, open_value, seal_value, verify_mac};
use crate::{Error, Identities};

/// Called for every scalar value of a document, with its path.
pub(crate) type Visit<'v, V> = dyn FnMut(&[String], &mut V) -> Result<(), Error> + 'v;

/// A format parsed into a tree.
pub(crate) trait StructuredFormat {
    /// A parsed document, and one of its scalar values.
    type Document;
    type Value;

    const FORMAT: Format;

    /// Parses a document; errors give the line, never the text.
    fn parse(source: &str) -> Result<Self::Document, Error>;

    /// Takes the `sops` section out of the document and reads it ([`Error::NotSops`] without one).
    fn take_metadata(document: &mut Self::Document) -> Result<Metadata, Error>;

    /// Whether the document has a `sops` section.
    fn has_metadata(document: &Self::Document) -> bool;

    /// Visits every scalar value, in document order. Paths follow the YAML rules: keys from the root,
    /// list items add no segment.
    fn walk(document: &mut Self::Document, visit: &mut Visit<'_, Self::Value>)
    -> Result<(), Error>;

    /// The clear value of a scalar (`None` for a value that sops leaves as it is, like `null`).
    fn to_clear(value: &Self::Value) -> Option<ClearValue>;

    /// Writes a decrypted value in place of the encrypted one.
    fn set_clear(value: &mut Self::Value, clear: &ClearValue, path: &[String])
    -> Result<(), Error>;

    /// Writes an `ENC[…]` text in place of a clear value.
    fn set_encrypted(value: &mut Self::Value, enc: String);

    /// Text of a document.
    fn render(document: &Self::Document) -> String;

    /// Encrypted values followed by the `sops` section.
    fn assemble(values: &str, metadata: &Metadata) -> String;
}

impl<F: StructuredFormat> Backend for F {
    fn open(source: &str, identities: &Identities) -> Result<OpenedFile, Error> {
        let mut document = F::parse(source)?;
        let metadata = F::take_metadata(&mut document)?;
        let encrypted_values = F::render(&document);
        let data_key = open_data_key(&metadata, identities)?;

        let mut mac = Mac::new(metadata.rules.mac_only_encrypted);
        F::walk(&mut document, &mut |path, value| {
            let Some(clear) = F::to_clear(value) else {
                return Ok(());
            };
            match open_value(path, &clear, &data_key, &metadata.rules, &mut mac)? {
                Opened::Unchanged => Ok(()),
                Opened::Decrypted(clear) => F::set_clear(value, &clear, path),
                Opened::Comment(_) => Err(corrupted(
                    path,
                    &format!("comment type in a {} file", F::FORMAT),
                )),
            }
        })?;
        let mac = verify_mac(mac, &metadata, &data_key)?;
        Ok(OpenedFile {
            data_key,
            metadata,
            encrypted_values,
            clear: F::render(&document).into_bytes().into(),
            mac,
        })
    }

    fn encrypt_values(
        clear: &[u8],
        data_key: &DataKey,
        rules: &EncryptionRules,
    ) -> Result<(String, String), Error> {
        let mut document = F::parse(text(clear, F::FORMAT)?)?;
        if F::has_metadata(&document) {
            return Err(Error::AlreadyEncrypted);
        }
        let mut mac = Mac::new(rules.mac_only_encrypted);
        F::walk(&mut document, &mut |path, value| {
            if let Some(clear) = F::to_clear(value)
                && let Some(enc) = seal_value(path, &clear, data_key, rules, &mut mac)?
            {
                F::set_encrypted(value, enc);
            }
            Ok(())
        })?;
        Ok((F::render(&document), mac.finish()))
    }

    fn assemble(values: &str, metadata: &Metadata) -> String {
        F::assemble(values, metadata)
    }

    fn metadata(source: &str) -> Result<Metadata, Error> {
        F::take_metadata(&mut F::parse(source)?)
    }
}
