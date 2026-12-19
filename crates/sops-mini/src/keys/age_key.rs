//! age wrapping of the data key: one ASCII-armored age file per recipient (`sops.age[].enc`).
//!
//! Classic X25519 (`age1…`) and post-quantum hybrid ML-KEM-768 + X25519 (`age1pq1…`) keys are
//! supported. Keys are parsed from text so that the `age` crate version is not part of the public API.

use std::io::{Read as _, Write as _};
use std::iter;

use age::armor::{ArmoredReader, ArmoredWriter, Format as ArmorFormat};
use age::{DecryptError, Decryptor, Encryptor, pq, x25519};
use zeroize::Zeroizing;

use crate::crypto::data_key::DataKey;
use crate::{Error, Options};

/// Prefix of post-quantum recipients.
const PQ_RECIPIENT_PREFIX: &str = "age1pq1";
/// Prefix of post-quantum identities.
const PQ_IDENTITY_PREFIX: &str = "AGE-SECRET-KEY-PQ-1";

/// A parsed age recipient.
pub(crate) enum AgeRecipient {
    // age deprecates classic recipients for *new* files; sops-mini must keep them to read and edit
    // existing sops files, and mixing with post-quantum ones is refused by default (see `check_mixing`).
    #[expect(
        deprecated,
        reason = "classic X25519 recipients are required for compatibility with existing sops files"
    )]
    Classic(x25519::Recipient),
    PostQuantum(pq::Recipient),
}

impl AgeRecipient {
    /// Parses a recipient; `position` (0-based) only serves the error message.
    pub(crate) fn parse(text: &str, position: usize) -> Result<Self, Error> {
        let text = text.trim();
        let parsed = if text.starts_with(PQ_RECIPIENT_PREFIX) {
            text.parse().map(Self::PostQuantum)
        } else {
            text.parse().map(Self::Classic)
        };
        parsed.map_err(|_| Error::InvalidKey {
            what: format!("age recipient #{}", position + 1),
        })
    }

    pub(crate) fn is_post_quantum(&self) -> bool {
        matches!(self, Self::PostQuantum(_))
    }

    /// Wraps the data key for this recipient, as an ASCII-armored age file.
    pub(crate) fn wrap(&self, data_key: &DataKey) -> Result<String, Error> {
        let recipient: &dyn age::Recipient = match self {
            Self::Classic(recipient) => recipient,
            Self::PostQuantum(recipient) => recipient,
        };
        armored_encrypt(recipient, data_key).map_err(|reason| Error::InvalidKey {
            what: format!("age recipient refused: {reason}"),
        })
    }
}

/// Refuses post-quantum and classic recipients together unless the options allow it.
pub(crate) fn check_mixing<'a>(
    recipients: impl IntoIterator<Item = &'a AgeRecipient>,
    options: &Options,
) -> Result<(), Error> {
    let (mut post_quantum, mut classic) = (false, false);
    for recipient in recipients {
        if recipient.is_post_quantum() {
            post_quantum = true;
        } else {
            classic = true;
        }
    }
    if post_quantum && classic && !options.allow_mixed_pq() {
        return Err(Error::MixedPostQuantum);
    }
    Ok(())
}

/// A parsed age identity.
pub(crate) enum AgeIdentity {
    Classic(x25519::Identity),
    PostQuantum(pq::Identity),
}

impl AgeIdentity {
    /// Parses an identity; `position` (0-based) only serves the error message.
    pub(crate) fn parse(text: &str, position: usize) -> Result<Self, Error> {
        let text = text.trim();
        let parsed = if text.starts_with(PQ_IDENTITY_PREFIX) {
            text.parse().map(Self::PostQuantum)
        } else {
            text.parse().map(Self::Classic)
        };
        parsed.map_err(|_| Error::InvalidKey {
            what: format!("age identity #{}", position + 1),
        })
    }

    fn as_dyn(&self) -> &dyn age::Identity {
        match self {
            Self::Classic(identity) => identity,
            Self::PostQuantum(identity) => identity,
        }
    }
}

/// Parses every identity.
pub(crate) fn parse_identities(texts: &[String]) -> Result<Vec<AgeIdentity>, Error> {
    texts
        .iter()
        .enumerate()
        .map(|(position, text)| AgeIdentity::parse(text, position))
        .collect()
}

/// Opens a wrapped data key (`enc` field) with the first identity that matches.
///
/// Returns `Ok(None)` when no identity matches this entry, so the caller can try the next one.
pub(crate) fn unwrap(enc: &str, identities: &[AgeIdentity]) -> Result<Option<DataKey>, Error> {
    let corrupted = |reason: &str| Error::Corrupted {
        path: "sops.age.enc".to_owned(),
        reason: reason.to_owned(),
    };
    let decryptor = Decryptor::new_buffered(ArmoredReader::new(enc.as_bytes()))
        .map_err(|_| corrupted("not a valid age file"))?;
    let mut reader = match decryptor.decrypt(identities.iter().map(AgeIdentity::as_dyn)) {
        Ok(reader) => reader,
        Err(DecryptError::NoMatchingKeys) => return Ok(None),
        Err(_) => return Err(corrupted("the age file cannot be decrypted")),
    };
    let mut plaintext = Zeroizing::new(Vec::new());
    reader
        .read_to_end(&mut plaintext)
        .map_err(|_| corrupted("the age file cannot be decrypted"))?;
    DataKey::from_slice(&plaintext)
        .map(Some)
        .ok_or_else(|| corrupted("the wrapped data key is not 32 bytes"))
}

/// Encrypts the data key to one recipient and returns the armored text.
fn armored_encrypt(recipient: &dyn age::Recipient, data_key: &DataKey) -> Result<String, String> {
    let encryptor =
        Encryptor::with_recipients(iter::once(recipient)).map_err(|error| error.to_string())?;
    let mut armored = Vec::new();
    let output = ArmoredWriter::wrap_output(&mut armored, ArmorFormat::AsciiArmor)
        .map_err(|error| error.to_string())?;
    let mut writer = encryptor
        .wrap_output(output)
        .map_err(|error| error.to_string())?;
    writer
        .write_all(data_key.as_bytes())
        .map_err(|error| error.to_string())?;
    writer
        .finish()
        .and_then(ArmoredWriter::finish)
        .map_err(|error| error.to_string())?;
    String::from_utf8(armored).map_err(|_| "armored output is not text".to_owned())
}

#[cfg(test)]
#[path = "age_key_tests.rs"]
mod tests;
