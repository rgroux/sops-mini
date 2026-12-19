//! Opening the data key of a file with the available identities.

use crate::crypto::data_key::DataKey;
use crate::format::metadata::Metadata;
use crate::keys::age_key;
use crate::{Error, Identities};

/// Opens the data key with the first identity that matches one of the file's recipients: age entries
/// first (local, no network), then Vault entries when a Vault token is given.
///
/// # Errors
/// [`Error::NoMatchingIdentity`] if nothing matches; [`Error::Corrupted`] if a matching entry is
/// damaged; [`Error::InvalidKey`] if an identity cannot be parsed; [`Error::Vault`] if Vault refuses;
/// [`Error::Unsupported`] for Vault entries when the `vault` feature is disabled.
pub(crate) fn open_data_key(
    metadata: &Metadata,
    identities: &Identities,
) -> Result<DataKey, Error> {
    let age_identities = age_key::parse_identities(identities.age())?;
    // A failing entry is reported only if no other entry opens the key.
    let mut failure = None;
    if !age_identities.is_empty() {
        for entry in &metadata.age {
            match age_key::unwrap(&entry.enc, &age_identities) {
                Ok(Some(data_key)) => return Ok(data_key),
                Ok(None) => {}
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
    }
    if let Some(token) = identities.vault_token() {
        match open_with_vault(metadata, token) {
            Ok(Some(data_key)) => return Ok(data_key),
            Ok(None) => {}
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    Err(failure.unwrap_or(Error::NoMatchingIdentity))
}

#[cfg(feature = "vault")]
fn open_with_vault(metadata: &Metadata, token: &str) -> Result<Option<DataKey>, Error> {
    let mut failure = None;
    for entry in &metadata.hc_vault {
        match crate::keys::vault_key::unwrap(entry, token) {
            Ok(data_key) => return Ok(Some(data_key)),
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    failure.map_or(Ok(None), Err)
}

#[cfg(not(feature = "vault"))]
fn open_with_vault(metadata: &Metadata, _token: &str) -> Result<Option<DataKey>, Error> {
    if metadata.hc_vault.is_empty() {
        Ok(None)
    } else {
        Err(Error::Unsupported {
            what: "OpenBao / Vault Transit keys (feature `vault` disabled)".to_owned(),
        })
    }
}
