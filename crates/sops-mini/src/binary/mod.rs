//! Binary files (feature `json`), compatible with sops: the whole content is one value, stored in the
//! JSON envelope that sops writes, `{"data": "ENC[…,type:str]", "sops": {…}}`.
//!
//! The content is any bytes. Like every value, it is authenticated with its path (`data:`) and enters
//! the MAC; an empty content stays `""`, as sops leaves empty strings. sops writes no encryption rule
//! in these files, and refuses an envelope with any other field.

use serde_json::Value;

use crate::crypto::aead;
use crate::crypto::data_key::DataKey;
use crate::crypto::mac::Mac;
use crate::format::enc_value;
use crate::format::metadata::Metadata;
use crate::format::rules::EncryptionRules;
use crate::format::value_type::ValueType;
use crate::json::backend::parse;
use crate::json::node::{Node, take};
use crate::json::{metadata, render};
use crate::keys::open::open_data_key;
use crate::tree::backend::{Backend, OpenedFile};
use crate::tree::value::{additional_data, corrupted, parse_enc, verify_mac};
use crate::{Error, Identities, Options};

/// The only data key of a binary file.
const DATA: &str = "data";

/// Binary files.
pub(crate) struct Binary;

impl Backend for Binary {
    fn new_file_rules(_options: &Options) -> Result<EncryptionRules, Error> {
        Ok(EncryptionRules::binary())
    }

    fn open(source: &str, identities: &Identities) -> Result<OpenedFile, Error> {
        let mut envelope = parse(source)?;
        let sops = take(&mut envelope, "sops").ok_or(Error::NotSops)?;
        let metadata = metadata::read(&sops.into())?;
        let path = [DATA.to_owned()];
        let data = take(&mut envelope, DATA)
            .ok_or_else(|| corrupted(&path, "no binary data in the file"))?;
        if let Some((other, _)) = envelope.first() {
            return Err(corrupted(
                std::slice::from_ref(other),
                "unexpected field in a binary file",
            ));
        }
        let Node::Scalar(Value::String(data)) = data else {
            return Err(corrupted(&path, "binary data is not a string"));
        };
        let data_key = open_data_key(&metadata, identities)?;

        let clear = if data.is_empty() {
            Vec::new().into()
        } else {
            if !enc_value::is_encrypted(&data) {
                return Err(corrupted(&path, "value is not encrypted"));
            }
            let enc = parse_enc(&data, &path)?;
            if enc.value_type != ValueType::Str {
                return Err(corrupted(&path, "binary data must have the type str"));
            }
            aead::decrypt(&data_key, &enc, additional_data(&path).as_bytes())
                .map_err(|_| corrupted(&path, "authentication failed"))?
        };
        let mut mac = Mac::new(metadata.rules.mac_only_encrypted);
        mac.update(&clear);
        let mac = verify_mac(mac, &metadata, &data_key)?;
        Ok(OpenedFile {
            data_key,
            metadata,
            encrypted_values: data,
            clear,
            mac,
        })
    }

    /// The values of a binary file are the text of `data`.
    fn encrypt_values(
        clear: &[u8],
        data_key: &DataKey,
        rules: &EncryptionRules,
    ) -> Result<(String, String), Error> {
        let mut mac = Mac::new(rules.mac_only_encrypted);
        mac.update(clear);
        let data = if clear.is_empty() {
            String::new()
        } else {
            let path = [DATA.to_owned()];
            let ad = additional_data(&path);
            aead::encrypt(data_key, clear, ad.as_bytes(), ValueType::Str)?.to_text()
        };
        Ok((data, mac.finish()))
    }

    fn assemble(data: &str, metadata: &Metadata) -> String {
        let envelope = vec![
            (DATA.to_owned(), Node::Scalar(Value::from(data))),
            ("sops".to_owned(), metadata::to_value(metadata).into()),
        ];
        render::render(&envelope)
    }

    fn metadata(source: &str) -> Result<Metadata, Error> {
        let sops = take(&mut parse(source)?, "sops").ok_or(Error::NotSops)?;
        metadata::read(&sops.into())
    }
}

#[cfg(test)]
#[path = "binary_tests.rs"]
mod tests;
