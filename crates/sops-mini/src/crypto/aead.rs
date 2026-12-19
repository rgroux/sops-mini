//! AES-256-GCM with the 32-byte IV used by sops.
//!
//! sops (Go) builds its GCM with `NewGCMWithNonceSize(32)`; the standard 12-byte nonce would produce
//! other ciphertexts, so the nonce size is a type parameter here. A fresh random IV is drawn for every
//! encryption: a (key, IV) pair is never reused.

use aes_gcm::aead::array::Array;
use aes_gcm::aead::consts::U32;
use aes_gcm::aes::Aes256;
use aes_gcm::{AeadInOut as _, AesGcm, KeyInit as _};
use zeroize::Zeroizing;

use crate::Error;
use crate::crypto::data_key::DataKey;
use crate::crypto::random;
use crate::format::enc_value::{EncValue, IV_LEN};
use crate::format::value_type::ValueType;

/// AES-256-GCM, 32-byte nonce, 16-byte tag.
type SopsGcm = AesGcm<Aes256, U32>;

/// Authentication failed: wrong key, wrong additional data or modified ciphertext.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuthenticationFailed;

/// Encrypts `plaintext` with a fresh random IV; `additional_data` is authenticated but not encrypted.
///
/// # Errors
/// [`Error::Random`] if no IV can be drawn.
pub(crate) fn encrypt(
    key: &DataKey,
    plaintext: &[u8],
    additional_data: &[u8],
    value_type: ValueType,
) -> Result<EncValue, Error> {
    let mut iv = [0; IV_LEN];
    random::fill(&mut iv)?;
    let mut data = plaintext.to_vec();
    let tag = cipher(key)
        .encrypt_inout_detached(
            &Array::from(iv),
            additional_data,
            data.as_mut_slice().into(),
        )
        // Only fails for inputs over 64 GiB, which a configuration value never reaches.
        .map_err(|_| Error::Unsupported {
            what: "value larger than the AES-GCM limit".to_owned(),
        })?;
    Ok(EncValue {
        data,
        iv,
        tag: tag.into(),
        value_type,
    })
}

/// Decrypts and authenticates a value.
///
/// # Errors
/// [`AuthenticationFailed`] if the tag does not match.
pub(crate) fn decrypt(
    key: &DataKey,
    value: &EncValue,
    additional_data: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AuthenticationFailed> {
    let mut data = Zeroizing::new(value.data.clone());
    cipher(key)
        .decrypt_inout_detached(
            &Array::from(value.iv),
            additional_data,
            data.as_mut_slice().into(),
            &Array::from(value.tag),
        )
        .map_err(|_| AuthenticationFailed)?;
    Ok(data)
}

fn cipher(key: &DataKey) -> SopsGcm {
    SopsGcm::new(&Array::from(*key.as_bytes()))
}

#[cfg(test)]
#[path = "aead_tests.rs"]
mod tests;
