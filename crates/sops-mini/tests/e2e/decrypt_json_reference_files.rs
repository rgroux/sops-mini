//! Every JSON file written by sops decrypts to exactly the text of `sops decrypt`, and keeps its
//! recipients.

use sops_mini::{Format, decrypt, recipients};

use crate::support::{identities, recipient, reference};

#[test]
fn decrypt_json_reference_files() {
    for (case, key) in [
        ("json-01-types", "age-classic-1"),
        ("json-02-nested", "age-classic-1"),
        ("json-03-empty", "age-classic-1"),
        ("json-04-pq", "age-pq-1"),
        ("json-05-two-recipients", "age-classic-2"),
        ("json-06-age-and-vault", "age-classic-1"),
        ("json-07-encrypted-regex", "age-classic-1"),
    ] {
        let encrypted = reference(&format!("encrypted/{case}.enc.json"));
        let clear = decrypt(&encrypted, Format::Json, &identities(key))
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(
            clear,
            reference(&format!("decrypted/{case}.json")),
            "{case}"
        );
        let listed = recipients(&encrypted, Format::Json).unwrap();
        assert!(listed.age().contains(&recipient(key)), "{case}");
    }
    let vault = reference("encrypted/json-06-age-and-vault.enc.json");
    assert_eq!(recipients(&vault, Format::Json).unwrap().vault().len(), 1);
}
