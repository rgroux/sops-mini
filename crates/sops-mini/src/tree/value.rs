//! One value of a document, the same for every format: how it is decrypted, encrypted and counted in
//! the MAC, and how the MAC of the file is checked at the end.
//!
//! The format backends only find the values and write the results back; the rules of sops live here.

use crate::Error;
use crate::crypto::aead;
use crate::crypto::data_key::DataKey;
use crate::crypto::mac::{self, Mac};
use crate::format::enc_value::{self, EncValue, EncValueError};
use crate::format::metadata::Metadata;
use crate::format::rules::EncryptionRules;
use crate::format::value_type::{ClearValue, ValueType};

/// A value of an encrypted file, once opened.
pub(crate) enum Opened {
    /// The value stays as it is: clear by the rules of the file, or an empty string.
    Unchanged,
    /// The decrypted value, to write in place of the `ENC[…]` text.
    Decrypted(ClearValue),
    /// A comment that sops stored as a list item (`- ENC[…,type:comment]`): only YAML has these, and
    /// they are not part of the MAC.
    Comment(EncValue),
}

/// Opens the value at `path`: decrypts it when its path is encrypted, and adds it to the MAC.
///
/// A clear value where sops would have encrypted one means the file was modified.
pub(crate) fn open_value(
    path: &[String],
    value: &ClearValue,
    data_key: &DataKey,
    rules: &EncryptionRules,
    mac: &mut Mac,
) -> Result<Opened, Error> {
    let encrypted = rules.is_encrypted(path);
    if let ClearValue::Str(text) = value
        && encrypted
        && enc_value::is_encrypted(text)
    {
        let enc = parse_enc(text, path)?;
        if enc.value_type == ValueType::Comment {
            return Ok(Opened::Comment(enc));
        }
        let plaintext = aead::decrypt(data_key, &enc, additional_data(path).as_bytes())
            .map_err(|_| corrupted(path, "authentication failed"))?;
        let clear = ClearValue::from_plaintext(enc.value_type, &plaintext)
            .map_err(|reason| corrupted(path, reason))?;
        mac.update(&plaintext);
        return Ok(Opened::Decrypted(clear));
    }
    if encrypted && !is_empty_text(value) {
        return Err(corrupted(path, "value is not encrypted"));
    }
    if rules.in_mac(encrypted) {
        mac.update(&value.to_plaintext());
    }
    Ok(Opened::Unchanged)
}

/// Adds the value at `path` to the MAC and encrypts it when its path is encrypted.
///
/// Returns the `ENC[…]` text to write in place of the value, or `None` when it stays clear.
pub(crate) fn seal_value(
    path: &[String],
    value: &ClearValue,
    data_key: &DataKey,
    rules: &EncryptionRules,
    mac: &mut Mac,
) -> Result<Option<String>, Error> {
    let encrypted = rules.is_encrypted(path);
    let plaintext = value.to_plaintext();
    if rules.in_mac(encrypted) {
        mac.update(&plaintext);
    }
    if !encrypted || is_empty_text(value) {
        return Ok(None);
    }
    let enc = aead::encrypt(
        data_key,
        &plaintext,
        additional_data(path).as_bytes(),
        value.value_type(),
    )?;
    Ok(Some(enc.to_text()))
}

/// sops leaves empty strings as they are.
fn is_empty_text(value: &ClearValue) -> bool {
    matches!(value, ClearValue::Str(text) if text.is_empty())
}

/// Additional data of a value, as sops computes it: the keys from the root joined and ended by `:`
/// (`ldap:bind_password:`). List items add no segment.
pub(crate) fn additional_data(path: &[String]) -> String {
    let mut text = path.join(":");
    text.push(':');
    text
}

/// Checks the MAC stored in the file against the one computed over the clear values; returns it.
pub(crate) fn verify_mac(
    mac: Mac,
    metadata: &Metadata,
    data_key: &DataKey,
) -> Result<String, Error> {
    let stored = EncValue::parse(&metadata.mac).map_err(|_| Error::Corrupted {
        path: "sops.mac".to_owned(),
        reason: "malformed encrypted MAC".to_owned(),
    })?;
    // A MAC that does not decrypt (modified `lastmodified`, IV or tag) is a mismatch as well.
    let stored = aead::decrypt(data_key, &stored, metadata.lastmodified.as_bytes())
        .map_err(|_| Error::MacMismatch)?;
    let computed = mac.finish();
    if mac::matches(&computed, &stored) {
        Ok(computed)
    } else {
        Err(Error::MacMismatch)
    }
}

/// Parses an `ENC[…]` text found at `path`.
pub(crate) fn parse_enc(text: &str, path: &[String]) -> Result<EncValue, Error> {
    EncValue::parse(text).map_err(|error| match error {
        // The name comes from the file: shown only if it looks like a cipher name, so that a clear
        // value starting with `ENC[` never ends up in an error message.
        EncValueError::UnsupportedCipher(cipher)
            if (1..=32).contains(&cipher.len())
                && cipher.bytes().all(|byte| {
                    byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'
                }) =>
        {
            Error::Unsupported {
                what: format!("cipher `{cipher}`"),
            }
        }
        EncValueError::UnsupportedCipher(_) => Error::Unsupported {
            what: "unknown cipher".to_owned(),
        },
        EncValueError::Malformed(reason) => corrupted(path, reason),
    })
}

/// Error for the value at `path`, shown as `ldap.bind_password`; the value itself is never quoted.
pub(crate) fn corrupted(path: &[String], reason: &str) -> Error {
    Error::Corrupted {
        path: path.join("."),
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
#[path = "value_tests.rs"]
mod tests;
