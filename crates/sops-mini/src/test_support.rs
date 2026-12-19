//! Helpers shared by unit tests: test keys, reference files written by sops, and the operations on text
//! documents (the backends work on bytes).

use std::fs;
use std::path::PathBuf;

use crate::crypto::aead;
use crate::format::value_type::ValueType;
use crate::keys::open::open_data_key;
use crate::tree::backend::Backend;
use crate::tree::operations;
use crate::{Error, Identities, Options, Recipients};

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// Content of a reference file, for example `encrypted/01-flat.enc.yaml`.
pub(crate) fn reference(relative: &str) -> String {
    fs::read_to_string(tests_dir().join("sops_reference").join(relative)).unwrap()
}

/// Secret key of a test key file, for example `age-classic-1`.
pub(crate) fn identity(name: &str) -> String {
    key_file(name)
        .lines()
        .find(|line| line.starts_with("AGE-SECRET-KEY"))
        .unwrap()
        .to_owned()
}

/// Public key of a test key file.
pub(crate) fn recipient(name: &str) -> String {
    key_file(name)
        .lines()
        .find_map(|line| line.strip_prefix("# public key: "))
        .unwrap()
        .to_owned()
}

fn key_file(name: &str) -> String {
    fs::read_to_string(tests_dir().join("keys").join(format!("{name}.txt"))).unwrap()
}

/// Encrypts a text document with the backend `B`, with default options.
pub(crate) fn encrypt_text<B: Backend>(
    clear: &str,
    recipients: &Recipients,
) -> Result<String, Error> {
    operations::encrypt::<B>(
        clear.as_bytes(),
        recipients,
        &Identities::new(),
        &Options::new(),
    )
}

/// Decrypts a text document with the backend `B`.
pub(crate) fn decrypt_text<B: Backend>(
    source: &str,
    identities: &Identities,
) -> Result<String, Error> {
    operations::decrypt::<B>(source, identities)
        .map(|clear| String::from_utf8(clear.to_vec()).unwrap())
}

/// Encrypts new text with the data key and recipients of an existing file.
pub(crate) fn reencrypt_text<B: Backend>(
    existing: &str,
    clear: &str,
    identities: &Identities,
) -> Result<String, Error> {
    operations::reencrypt::<B>(existing, clear.as_bytes(), identities)
}

/// An `ENC[…]` text sealed with the data key of `file`, as sops would write it. Lets tests build what
/// sops-mini never writes itself (encrypted comments) or values damaged on purpose.
pub(crate) fn seal_with_key_of<B: Backend>(
    file: &str,
    identities: &Identities,
    plaintext: &[u8],
    additional_data: &str,
    value_type: ValueType,
) -> String {
    let metadata = B::metadata(file).unwrap();
    let data_key = open_data_key(&metadata, identities).unwrap();
    aead::encrypt(&data_key, plaintext, additional_data.as_bytes(), value_type)
        .unwrap()
        .to_text()
}
