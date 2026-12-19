//! The sops MAC: SHA-512 over the clear text of the values, in document order, as upper-case hex.
//!
//! The hex text is then encrypted like a value (type `str`) with `lastmodified` as additional data and
//! stored in `sops.mac`. Comments are not part of it. With `mac_only_encrypted`, sops starts the hash
//! with a fixed initialization before the (encrypted) values.

use sha2::{Digest as _, Sha512};
use subtle::ConstantTimeEq as _;

use crate::crypto::hex;

/// First bytes hashed by sops when `mac_only_encrypted` is set (its `MACOnlyEncryptedInitialization`):
/// the SHA-256 digest of the text `sops`.
const MAC_ONLY_ENCRYPTED_INITIALIZATION: [u8; 32] = [
    0x8a, 0x3f, 0xd2, 0xad, 0x54, 0xce, 0x66, 0x52, 0x7b, 0x10, 0x34, 0xf3, 0xd1, 0x47, 0xbe, 0x0b,
    0x0b, 0x97, 0x5b, 0x3b, 0xf4, 0x4f, 0x72, 0xc6, 0xfd, 0xad, 0xec, 0x81, 0x76, 0xf2, 0x7d, 0x69,
];

/// Running MAC computation.
#[derive(Clone)]
pub(crate) struct Mac(Sha512);

impl Mac {
    /// A new MAC, for a file with or without `mac_only_encrypted`.
    pub(crate) fn new(mac_only_encrypted: bool) -> Self {
        let mut hash = Sha512::new();
        if mac_only_encrypted {
            hash.update(MAC_ONLY_ENCRYPTED_INITIALIZATION);
        }
        Self(hash)
    }

    /// Adds the clear text of one value.
    pub(crate) fn update(&mut self, plaintext: &[u8]) {
        self.0.update(plaintext);
    }

    /// Final MAC text (128 upper-case hex characters).
    pub(crate) fn finish(self) -> String {
        hex::encode_upper(&self.0.finalize())
    }
}

/// Compares a computed MAC with the one stored in the file, in constant time.
pub(crate) fn matches(computed: &str, stored: &[u8]) -> bool {
    // The length is not secret (always 128 for a valid file); the content comparison is constant time.
    computed.len() == stored.len() && bool::from(computed.as_bytes().ct_eq(stored))
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
