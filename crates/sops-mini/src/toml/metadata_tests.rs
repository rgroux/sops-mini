use toml_edit::{DocumentMut, Item};

use super::{read, render};
use crate::Error;
use crate::format::metadata::{AgeEntry, Metadata, VaultEntry};
use crate::format::rules::EncryptionRules;

fn metadata() -> Metadata {
    Metadata {
        age: vec![AgeEntry {
            recipient: "age1recipient".to_owned(),
            // Without the final newline: `render` adds it so that the literal string stays valid.
            enc: "-----BEGIN AGE ENCRYPTED FILE-----\nYWdl\n-----END AGE ENCRYPTED FILE-----"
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

fn read_text(text: &str) -> Result<Metadata, Error> {
    let document = text.parse::<DocumentMut>().unwrap();
    // A missing `[sops]` table is read as `Item::None`, like the backend does.
    read(document.get("sops").unwrap_or(&Item::None))
}

#[test]
fn rendered_table_reads_back_identically() {
    let original = metadata();
    let text = render(&original);
    assert!(text.contains("mac_only_encrypted = true"));
    assert!(text.contains("[[sops.hc_vault]]"));
    let mut expected = original;
    expected.age[0].enc.push('\n');
    assert_eq!(read_text(&text).unwrap(), expected);
}

#[test]
fn inline_tables_and_other_value_types_are_read() {
    // Hand-written forms: inline tables, an unquoted date and a number for `version`.
    let text = "sops = { lastmodified = 2026-12-15T10:00:00Z, mac = \"ENC[x]\", version = 3.7, \
                mac_only_encrypted = false, age = [{ recipient = \"age1x\", enc = \"armored\" }] }\n";
    let metadata = read_text(text).unwrap();
    assert_eq!(metadata.lastmodified, "2026-12-15T10:00:00Z");
    assert_eq!(metadata.version, "3.7");
    assert_eq!(metadata.age[0].recipient, "age1x");
    assert!(!metadata.rules.mac_only_encrypted);

    // An integer is accepted as text; a boolean is not.
    let text = "[sops]\nlastmodified = \"t\"\nmac = \"m\"\nversion = 3\n";
    assert_eq!(read_text(text).unwrap().version, "3");
    let text = "[sops]\nlastmodified = \"t\"\nmac = true\n";
    assert!(matches!(read_text(text), Err(Error::Corrupted { .. })));
}

#[test]
fn a_missing_table_is_refused() {
    assert!(matches!(read_text("a = 1\n"), Err(Error::Corrupted { .. })));
}
