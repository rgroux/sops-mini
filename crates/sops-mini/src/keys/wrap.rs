//! Wrapping the data key for every recipient of a file.

use crate::crypto::data_key::DataKey;
use crate::format::metadata::{AgeEntry, Metadata, VaultEntry};
use crate::keys::age_key::{self, AgeRecipient};
use crate::{Error, Identities, Options, Recipients, VaultKey};

/// Wrapped data keys, one entry per recipient.
#[derive(Debug, Default)]
pub(crate) struct Wrapped {
    pub(crate) age: Vec<AgeEntry>,
    pub(crate) hc_vault: Vec<VaultEntry>,
}

impl Wrapped {
    /// The entries of an existing file.
    pub(crate) fn of(metadata: &Metadata) -> Self {
        Self {
            age: metadata.age.clone(),
            hc_vault: metadata.hc_vault.clone(),
        }
    }
}

/// Wraps the data key for each recipient.
///
/// An entry of `previous` for the same recipient is kept as it is (same data key, so it still opens
/// it): an unchanged recipient does not produce a diff, and needs no Vault call. Duplicate recipients
/// are written once.
///
/// # Errors
/// [`Error::NoRecipient`], [`Error::InvalidKey`], [`Error::MixedPostQuantum`] (unless allowed by
/// `options`), [`Error::Vault`] (no token, Vault refuses), or [`Error::Unsupported`] for Vault
/// recipients when the `vault` feature is disabled.
pub(crate) fn wrap_for_recipients(
    data_key: &DataKey,
    recipients: &Recipients,
    identities: &Identities,
    previous: &Wrapped,
    options: &Options,
) -> Result<Wrapped, Error> {
    if recipients.is_empty() {
        return Err(Error::NoRecipient);
    }
    Ok(Wrapped {
        age: wrap_age(data_key, recipients.age(), &previous.age, options)?,
        hc_vault: wrap_vault(data_key, recipients.vault(), identities, &previous.hc_vault)?,
    })
}

fn wrap_age(
    data_key: &DataKey,
    recipients: &[String],
    previous: &[AgeEntry],
    options: &Options,
) -> Result<Vec<AgeEntry>, Error> {
    let mut texts: Vec<&str> = Vec::new();
    for text in recipients.iter().map(|text| text.trim()) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    let parsed = texts
        .iter()
        .enumerate()
        .map(|(position, text)| AgeRecipient::parse(text, position))
        .collect::<Result<Vec<_>, _>>()?;
    age_key::check_mixing(&parsed, options)?;

    texts
        .iter()
        .zip(&parsed)
        .map(|(text, recipient)| {
            if let Some(entry) = previous.iter().find(|entry| entry.recipient == *text) {
                return Ok(entry.clone());
            }
            Ok(AgeEntry {
                recipient: (*text).to_owned(),
                enc: recipient.wrap(data_key)?,
            })
        })
        .collect()
}

fn wrap_vault(
    data_key: &DataKey,
    keys: &[VaultKey],
    identities: &Identities,
    previous: &[VaultEntry],
) -> Result<Vec<VaultEntry>, Error> {
    let mut entries: Vec<VaultEntry> = Vec::new();
    for key in keys {
        let same = |entry: &VaultEntry| {
            entry.vault_address == key.address()
                && entry.engine_path == key.engine_path()
                && entry.key_name == key.key_name()
        };
        if entries.iter().any(same) {
            continue;
        }
        if let Some(entry) = previous.iter().find(|entry| same(entry)) {
            entries.push(entry.clone());
            continue;
        }
        let token = identities.vault_token().ok_or_else(|| Error::Vault {
            reason: "a token is needed to wrap the data key".to_owned(),
        })?;
        entries.push(vault_wrap(data_key, key, token)?);
    }
    Ok(entries)
}

#[cfg(feature = "vault")]
fn vault_wrap(data_key: &DataKey, key: &VaultKey, token: &str) -> Result<VaultEntry, Error> {
    crate::keys::vault_key::wrap(data_key, key, token)
}

#[cfg(not(feature = "vault"))]
fn vault_wrap(_data_key: &DataKey, _key: &VaultKey, _token: &str) -> Result<VaultEntry, Error> {
    Err(Error::Unsupported {
        what: "OpenBao / Vault Transit recipients (feature `vault` disabled)".to_owned(),
    })
}
