//! Text form of an encrypted value: `ENC[AES256_GCM,data:<b64>,iv:<b64>,tag:<b64>,type:<type>]`.
//!
//! Fields are in this fixed order, base64 is standard with padding (as written by sops).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::format::value_type::ValueType;

/// IV length written by sops (it uses AES-GCM with a 32-byte nonce, not the usual 12).
pub(crate) const IV_LEN: usize = 32;
/// GCM authentication tag length.
pub(crate) const TAG_LEN: usize = 16;

const CIPHER: &str = "AES256_GCM";

/// A parsed encrypted value. It holds only ciphertext: nothing here is secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EncValue {
    pub(crate) data: Vec<u8>,
    pub(crate) iv: [u8; IV_LEN],
    pub(crate) tag: [u8; TAG_LEN],
    pub(crate) value_type: ValueType,
}

/// Why an `ENC[…]` text could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EncValueError {
    /// Well formed, but with a cipher other than `AES256_GCM`.
    UnsupportedCipher(String),
    /// Not a valid encrypted value.
    Malformed(&'static str),
}

/// True when the text looks like an encrypted value (sops tests the same prefix).
pub(crate) fn is_encrypted(text: &str) -> bool {
    text.starts_with("ENC[")
}

impl EncValue {
    /// Parses the text of an encrypted value.
    pub(crate) fn parse(text: &str) -> Result<Self, EncValueError> {
        let inner = text
            .strip_prefix("ENC[")
            .and_then(|rest| rest.strip_suffix(']'))
            .ok_or(EncValueError::Malformed("not an ENC[…] value"))?;
        let mut fields = inner.split(',');

        // `split` always yields a first item, possibly empty.
        let cipher = fields.next().unwrap_or_default();
        if cipher != CIPHER {
            return Err(EncValueError::UnsupportedCipher(cipher.to_owned()));
        }
        let data = decode(field(fields.next(), "data")?)?;
        let iv = decode_exact(field(fields.next(), "iv")?, "IV is not 32 bytes")?;
        let tag = decode_exact(field(fields.next(), "tag")?, "tag is not 16 bytes")?;
        let value_type = ValueType::from_name(field(fields.next(), "type")?)
            .ok_or(EncValueError::Malformed("unknown value type"))?;
        if fields.next().is_some() {
            return Err(EncValueError::Malformed("unexpected field"));
        }
        Ok(Self {
            data,
            iv,
            tag,
            value_type,
        })
    }

    /// Text written in the document.
    pub(crate) fn to_text(&self) -> String {
        format!(
            "ENC[{CIPHER},data:{},iv:{},tag:{},type:{}]",
            STANDARD.encode(&self.data),
            STANDARD.encode(self.iv),
            STANDARD.encode(self.tag),
            self.value_type.name()
        )
    }
}

/// Returns the value of `name:<value>`, checking the field name.
fn field<'a>(field: Option<&'a str>, name: &'static str) -> Result<&'a str, EncValueError> {
    field
        .and_then(|field| field.strip_prefix(name))
        .and_then(|rest| rest.strip_prefix(':'))
        .ok_or(EncValueError::Malformed(match name {
            "data" => "missing data field",
            "iv" => "missing iv field",
            "tag" => "missing tag field",
            _ => "missing type field",
        }))
}

fn decode(text: &str) -> Result<Vec<u8>, EncValueError> {
    STANDARD
        .decode(text)
        .map_err(|_| EncValueError::Malformed("invalid base64"))
}

fn decode_exact<const N: usize>(
    text: &str,
    wrong_length: &'static str,
) -> Result<[u8; N], EncValueError> {
    decode(text)?
        .try_into()
        .map_err(|_| EncValueError::Malformed(wrong_length))
}

#[cfg(test)]
#[path = "enc_value_tests.rs"]
mod tests;
