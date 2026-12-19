//! The data key: 32 random bytes that encrypt every value of a file.

use std::fmt;

use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::Error;
use crate::crypto::random;

/// Length of a data key (AES-256).
pub(crate) const DATA_KEY_LEN: usize = 32;

/// A data key, zeroized on drop and never printed.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub(crate) struct DataKey([u8; DATA_KEY_LEN]);

impl DataKey {
    /// A new random data key.
    ///
    /// # Errors
    /// [`Error::Random`] if the system generator fails.
    pub(crate) fn generate() -> Result<Self, Error> {
        let mut key = Self([0; DATA_KEY_LEN]);
        random::fill(&mut key.0)?;
        Ok(key)
    }

    /// A data key from bytes unwrapped by a key service (age, Vault).
    ///
    /// Returns `None` when the length is wrong.
    pub(crate) fn from_slice(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Self)
    }

    /// Raw key bytes.
    pub(crate) fn as_bytes(&self) -> &[u8; DATA_KEY_LEN] {
        &self.0
    }
}

impl fmt::Debug for DataKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DataKey(<redacted>)")
    }
}

#[cfg(test)]
#[path = "data_key_tests.rs"]
mod tests;
