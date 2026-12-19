//! Public functions of the crate. Each one runs the shared operation (`tree/operations.rs`) with the
//! backend of the requested format.

#[cfg(feature = "json")]
use crate::binary::Binary;
#[cfg(feature = "json")]
use crate::json::backend::Json;
#[cfg(feature = "toml")]
use crate::toml::backend::Toml;
use crate::tree::backend::Backend as _;
use crate::tree::operations;
use crate::yaml::backend::Yaml;
use crate::{Error, Format, Identities, Options, Recipients, VaultKey};

/// Evaluates `$body` with the type `B` set to the backend of `$format`; a format whose feature is
/// disabled gives [`Error::Unsupported`].
macro_rules! with_backend {
    ($format:expr, $body:expr) => {
        match $format {
            Format::Yaml => {
                type B = Yaml;
                $body
            }
            #[cfg(feature = "toml")]
            Format::Toml => {
                type B = Toml;
                $body
            }
            #[cfg(feature = "json")]
            Format::Json => {
                type B = Json;
                $body
            }
            #[cfg(feature = "json")]
            Format::Binary => {
                type B = Binary;
                $body
            }
            #[cfg(not(feature = "toml"))]
            Format::Toml => Err(disabled("TOML documents", "toml")),
            #[cfg(not(feature = "json"))]
            Format::Json | Format::Binary => Err(disabled("JSON and binary files", "json")),
        }
    };
}

/// Decrypts a sops file and returns the clear document, without its `sops` section.
///
/// Every value is authenticated with its path, and the MAC of the file is always verified: any
/// modification of a value, of the MAC or of `lastmodified` gives an error. Comments are kept (and
/// decrypted when sops encrypted them); the layout of the file is preserved.
///
/// # Errors
/// - [`Error::NotSops`] if the document has no `sops` section;
/// - [`Error::NoMatchingIdentity`] if no identity opens the data key;
/// - [`Error::InvalidKey`] if an age identity cannot be parsed, [`Error::Vault`] if Vault refuses;
/// - [`Error::MacMismatch`] or [`Error::Corrupted`] if the file was modified or damaged;
/// - [`Error::Unsupported`] for key services, rules or constructs outside the scope of sops-mini;
/// - [`Error::Parse`] if the document is not valid.
pub fn decrypt(input: &str, format: Format, identities: &Identities) -> Result<String, Error> {
    with_backend!(format, operations::decrypt::<B>(input, identities)).and_then(|clear| {
        // Only a binary file can hold something else than UTF-8 text.
        String::from_utf8(clear.to_vec()).map_err(|_| Error::Unsupported {
            what: "binary content that is not UTF-8 text (use `decrypt_binary`)".to_owned(),
        })
    })
}

/// Encrypts a clear document for the given recipients, with a new data key.
///
/// Values are replaced in place; comments, blank lines and layout are kept, and comments are never
/// encrypted. By default, keys ending with `_unencrypted` keep their value (and subtree) in clear;
/// [`Options::with_encrypted_regex`] and [`Options::with_unencrypted_regex`] choose another rule. The
/// result opens with `sops` as well as with [`decrypt`].
///
/// `identities` is only used for an OpenBao / Vault token, when Transit recipients are given.
///
/// # Errors
/// - [`Error::NoRecipient`] if `recipients` is empty;
/// - [`Error::MixedPostQuantum`] if post-quantum and classic age recipients are mixed without
///   [`Options::with_allow_mixed_pq`];
/// - [`Error::InvalidKey`] for an invalid recipient;
/// - [`Error::AlreadyEncrypted`] if the document already has a `sops` section;
/// - [`Error::InvalidRule`] for an invalid rule pattern in `options`;
/// - [`Error::Parse`] or [`Error::Unsupported`] for the document itself.
pub fn encrypt(
    clear: &str,
    format: Format,
    recipients: &Recipients,
    identities: &Identities,
    options: &Options,
) -> Result<String, Error> {
    with_backend!(
        format,
        operations::encrypt::<B>(clear.as_bytes(), recipients, identities, options)
    )
}

/// Encrypts new clear content with the data key and recipients of an existing file, which is what
/// `sops edit` does. The existing file is fully verified first.
///
/// # Errors
/// The errors of [`decrypt`] for `existing`, and of [`encrypt`] for `clear`.
pub fn reencrypt(
    existing: &str,
    clear: &str,
    format: Format,
    identities: &Identities,
) -> Result<String, Error> {
    with_backend!(
        format,
        operations::reencrypt::<B>(existing, clear.as_bytes(), identities)
    )
}

/// Sets the recipients of an existing file (adding and removing), like `sops updatekeys`.
///
/// The data key and the encrypted values are unchanged: the key is wrapped again for new recipients,
/// entries of unchanged recipients are kept. The existing file is fully verified first.
///
/// A removed recipient who kept an older copy of the file (a backup, the history of a repository)
/// still has the data key, and so can read the values of this file and of its next versions. Use
/// [`rotate`] when removing recipients.
///
/// # Errors
/// The errors of [`decrypt`] for `existing`, and the recipient errors of [`encrypt`].
pub fn update_recipients(
    existing: &str,
    format: Format,
    identities: &Identities,
    recipients: &Recipients,
    options: &Options,
) -> Result<String, Error> {
    with_backend!(
        format,
        operations::update_recipients::<B>(existing, identities, recipients, options)
    )
}

/// Encrypts the content of an existing file again, for `recipients`, with a new data key (like
/// `sops rotate`). Every value is encrypted again; the encryption rule of the file is kept.
///
/// After this, the old data key opens nothing new: a removed recipient who kept an older copy of the
/// file can read that copy, but neither this version nor the next ones. The existing file is fully
/// verified first.
///
/// # Errors
/// The errors of [`decrypt`] for `existing`, and the recipient errors of [`encrypt`].
pub fn rotate(
    existing: &str,
    format: Format,
    identities: &Identities,
    recipients: &Recipients,
    options: &Options,
) -> Result<String, Error> {
    with_backend!(
        format,
        operations::rotate::<B>(existing, identities, recipients, options)
    )
}

/// Lists the recipients of a sops file, without decrypting it.
///
/// # Errors
/// [`Error::NotSops`], [`Error::Parse`], or [`Error::Unsupported`] for metadata outside the scope of
/// sops-mini.
pub fn recipients(input: &str, format: Format) -> Result<Recipients, Error> {
    let metadata = with_backend!(format, B::metadata(input))?;
    let mut recipients = Recipients::new();
    for entry in metadata.age {
        recipients = recipients.with_age(entry.recipient);
    }
    for entry in metadata.hc_vault {
        recipients = recipients.with_vault(VaultKey::new(
            entry.vault_address,
            entry.engine_path,
            entry.key_name,
        ));
    }
    Ok(recipients)
}

/// Error for a format whose cargo feature is disabled.
#[cfg(not(all(feature = "toml", feature = "json")))]
fn disabled(what: &str, feature: &str) -> Error {
    Error::Unsupported {
        what: format!("{what} (feature `{feature}` disabled)"),
    }
}

/// Encrypts any content as a binary file (the JSON envelope of sops), for the given recipients, with a
/// new data key. [`encrypt`] with [`Format::Binary`] does the same for text.
///
/// # Errors
/// The errors of [`encrypt`] about recipients and keys.
#[cfg(feature = "json")]
pub fn encrypt_binary(
    content: &[u8],
    recipients: &Recipients,
    identities: &Identities,
    options: &Options,
) -> Result<String, Error> {
    operations::encrypt::<Binary>(content, recipients, identities, options)
}

/// Decrypts a binary file and returns its content, whatever bytes it holds. [`decrypt`] with
/// [`Format::Binary`] does the same when the content is UTF-8 text.
///
/// # Errors
/// The errors of [`decrypt`].
#[cfg(feature = "json")]
pub fn decrypt_binary(input: &str, identities: &Identities) -> Result<Vec<u8>, Error> {
    operations::decrypt::<Binary>(input, identities).map(|content| content.to_vec())
}

/// Encrypts new content with the data key and recipients of an existing binary file (`sops edit`).
///
/// # Errors
/// The errors of [`reencrypt`].
#[cfg(feature = "json")]
pub fn reencrypt_binary(
    existing: &str,
    content: &[u8],
    identities: &Identities,
) -> Result<String, Error> {
    operations::reencrypt::<Binary>(existing, content, identities)
}
