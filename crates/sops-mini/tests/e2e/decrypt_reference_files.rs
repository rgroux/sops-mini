//! Every file written by sops decrypts to the same values and comments as `sops decrypt`.

use sops_mini::{Format, decrypt};

use crate::support::{CASES, assert_same_document, encrypted, identities, key_of, reference};

#[test]
fn decrypt_reference_files() {
    for case in CASES {
        let clear = decrypt(&encrypted(case), Format::Yaml, &identities(key_of(case)))
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert!(
            !clear.contains("sops:"),
            "{case}: metadata left in the output"
        );
        assert_same_document(&clear, &reference(&format!("decrypted/{case}.yaml")), case);
    }
}
