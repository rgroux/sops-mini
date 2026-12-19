//! The operations of the public API, the same for every file format.

use zeroize::Zeroizing;

use crate::crypto::aead;
use crate::crypto::data_key::DataKey;
use crate::format::metadata::{Metadata, SOPS_FORMAT_VERSION};
use crate::format::rules::EncryptionRules;
use crate::format::timestamp;
use crate::format::value_type::ValueType;
use crate::keys::wrap::{Wrapped, wrap_for_recipients};
use crate::tree::backend::Backend;
use crate::{Error, Identities, Options, Recipients};

/// Decrypts a sops file.
pub(crate) fn decrypt<B: Backend>(
    source: &str,
    identities: &Identities,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    B::open(source, identities).map(|opened| opened.clear)
}

/// Encrypts a clear content for `recipients`, with a new data key.
pub(crate) fn encrypt<B: Backend>(
    clear: &[u8],
    recipients: &Recipients,
    identities: &Identities,
    options: &Options,
) -> Result<String, Error> {
    let rules = B::new_file_rules(options)?;
    let data_key = DataKey::generate()?;
    let wrapped = wrap_for_recipients(
        &data_key,
        recipients,
        identities,
        &Wrapped::default(),
        options,
    )?;
    let (values, mac) = B::encrypt_values(clear, &data_key, &rules)?;
    let metadata = seal_metadata(&data_key, &mac, wrapped, &rules)?;
    Ok(B::assemble(&values, &metadata))
}

/// Encrypts new clear content with the data key, recipients and rules of an existing file.
pub(crate) fn reencrypt<B: Backend>(
    existing: &str,
    clear: &[u8],
    identities: &Identities,
) -> Result<String, Error> {
    let opened = B::open(existing, identities)?;
    let rules = &opened.metadata.rules;
    let (values, mac) = B::encrypt_values(clear, &opened.data_key, rules)?;
    let wrapped = Wrapped::of(&opened.metadata);
    let metadata = seal_metadata(&opened.data_key, &mac, wrapped, rules)?;
    Ok(B::assemble(&values, &metadata))
}

/// Sets the recipients of an existing file; values and data key are unchanged.
pub(crate) fn update_recipients<B: Backend>(
    existing: &str,
    identities: &Identities,
    recipients: &Recipients,
    options: &Options,
) -> Result<String, Error> {
    let opened = B::open(existing, identities)?;
    let previous = Wrapped::of(&opened.metadata);
    let wrapped =
        wrap_for_recipients(&opened.data_key, recipients, identities, &previous, options)?;
    let rules = &opened.metadata.rules;
    let metadata = seal_metadata(&opened.data_key, &opened.mac, wrapped, rules)?;
    Ok(B::assemble(&opened.encrypted_values, &metadata))
}

/// Encrypts the content of an existing file again for `recipients`, with a new data key.
pub(crate) fn rotate<B: Backend>(
    existing: &str,
    identities: &Identities,
    recipients: &Recipients,
    options: &Options,
) -> Result<String, Error> {
    let opened = B::open(existing, identities)?;
    let rules = &opened.metadata.rules;
    let data_key = DataKey::generate()?;
    let wrapped = wrap_for_recipients(
        &data_key,
        recipients,
        identities,
        &Wrapped::default(),
        options,
    )?;
    let (values, mac) = B::encrypt_values(&opened.clear, &data_key, rules)?;
    let metadata = seal_metadata(&data_key, &mac, wrapped, rules)?;
    Ok(B::assemble(&values, &metadata))
}

/// Metadata with new keys, a new `lastmodified` and the MAC encrypted with it, written with `rules`.
fn seal_metadata(
    data_key: &DataKey,
    mac: &str,
    wrapped: Wrapped,
    rules: &EncryptionRules,
) -> Result<Metadata, Error> {
    let lastmodified = timestamp::now();
    let mac = aead::encrypt(
        data_key,
        mac.as_bytes(),
        lastmodified.as_bytes(),
        ValueType::Str,
    )?;
    Ok(Metadata {
        age: wrapped.age,
        hc_vault: wrapped.hc_vault,
        lastmodified,
        mac: mac.to_text(),
        rules: rules.clone(),
        version: SOPS_FORMAT_VERSION.to_owned(),
    })
}
