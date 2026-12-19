use serde_json::json;

use super::{read, to_value};
use crate::Error;
use crate::format::metadata::{AgeEntry, Metadata, VaultEntry};
use crate::format::rules::EncryptionRules;

fn metadata() -> Metadata {
    Metadata {
        age: vec![AgeEntry {
            recipient: "age1recipient".to_owned(),
            enc: "-----BEGIN AGE ENCRYPTED FILE-----\nYWdl\n-----END AGE ENCRYPTED FILE-----\n"
                .to_owned(),
        }],
        hc_vault: vec![VaultEntry {
            vault_address: "https://vault:8200".to_owned(),
            engine_path: "transit".to_owned(),
            key_name: "sops".to_owned(),
            created_at: "2026-12-15T10:00:00Z".to_owned(),
            enc: "vault:v1:abc".to_owned(),
        }],
        lastmodified: "2026-12-15T10:00:00Z".to_owned(),
        mac: "ENC[AES256_GCM,data:x,iv:y,tag:z,type:str]".to_owned(),
        rules: EncryptionRules {
            mac_only_encrypted: true,
            ..EncryptionRules::new_file()
        },
        version: "3.13.3".to_owned(),
    }
}

#[test]
fn written_object_reads_back_identically() {
    let value = to_value(&metadata());
    assert_eq!(read(&value).unwrap(), metadata());
}

#[test]
fn fields_are_in_the_order_of_sops() {
    let value = to_value(&metadata());
    let keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "age",
            "hc_vault",
            "lastmodified",
            "mac",
            "mac_only_encrypted",
            "unencrypted_suffix",
            "version"
        ]
    );
    let vault: Vec<&String> = value["hc_vault"][0].as_object().unwrap().keys().collect();
    assert_eq!(
        vault,
        [
            "created_at",
            "enc",
            "engine_path",
            "key_name",
            "vault_address"
        ]
    );
}

#[test]
fn numbers_are_read_as_text_and_other_types_refused() {
    let read_version = |version| {
        read(&json!({"lastmodified": "t", "mac": "m", "version": version})).map(|m| m.version)
    };
    assert_eq!(read_version(json!(3)).unwrap(), "3");
    assert_eq!(read_version(json!(3.7)).unwrap(), "3.7");
    assert!(matches!(
        read_version(json!(true)),
        Err(Error::Corrupted { .. })
    ));
    assert!(matches!(read(&json!([1])), Err(Error::Corrupted { .. })));
}
