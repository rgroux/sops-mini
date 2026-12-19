//! What a file format provides to the shared operations (`operations.rs`): opening a file, encrypting
//! the values of a clear document, writing values and metadata together, reading the metadata alone.
//!
//! Clear contents are bytes, so that binary files go through the same operations as documents; the text
//! formats check that their input is UTF-8.

use zeroize::Zeroizing;

use crate::crypto::data_key::DataKey;
use crate::format::Format;
use crate::format::metadata::Metadata;
use crate::format::rules::EncryptionRules;
use crate::{Error, Identities, Options};

/// A sops file whose data key is open and whose MAC was verified.
pub(crate) struct OpenedFile {
    pub(crate) data_key: DataKey,
    pub(crate) metadata: Metadata,
    /// The file without its `sops` section (values still encrypted).
    pub(crate) encrypted_values: String,
    /// Clear content, without the `sops` section.
    pub(crate) clear: Zeroizing<Vec<u8>>,
    /// Verified MAC text.
    pub(crate) mac: String,
}

/// A file format.
pub(crate) trait Backend {
    /// Encryption rules of a new file (binary files have none).
    fn new_file_rules(options: &Options) -> Result<EncryptionRules, Error> {
        EncryptionRules::for_new_file(options)
    }

    /// Opens a sops file: data key, every value decrypted, MAC verified.
    fn open(source: &str, identities: &Identities) -> Result<OpenedFile, Error>;

    /// Encrypts every value of a clear content; returns the encrypted values and the MAC text.
    fn encrypt_values(
        clear: &[u8],
        data_key: &DataKey,
        rules: &EncryptionRules,
    ) -> Result<(String, String), Error>;

    /// Encrypted values followed by the `sops` metadata.
    fn assemble(values: &str, metadata: &Metadata) -> String;

    /// Reads the metadata of a sops file, without opening it.
    fn metadata(source: &str) -> Result<Metadata, Error>;
}

/// The clear content of a text format.
pub(crate) fn text(clear: &[u8], format: Format) -> Result<&str, Error> {
    std::str::from_utf8(clear).map_err(|_| Error::Parse {
        format,
        line: None,
        reason: "not UTF-8 text".to_owned(),
    })
}

/// Clear text as bytes, still wiped on drop.
pub(crate) fn into_bytes(mut text: Zeroizing<String>) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(std::mem::take(&mut *text).into_bytes())
}
