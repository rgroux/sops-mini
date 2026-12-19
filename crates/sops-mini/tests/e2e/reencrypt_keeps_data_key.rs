//! `reencrypt` writes new values with the data key and recipients of the existing file (what `sops edit`
//! does): every recipient still opens it, the wrapped keys are unchanged.

use sops_mini::{Error, Format, decrypt, reencrypt};

use crate::support::{encrypted, identities};

/// The `sops.age` part of a document (wrapped data keys and recipients).
fn age_section(document: &str) -> &str {
    let start = document.find("    age:\n").unwrap();
    let end = document.find("    lastmodified:").unwrap();
    &document[start..end]
}

#[test]
fn reencrypt_keeps_data_key() {
    let existing = encrypted("11-two-recipients");
    let updated_clear = "greeting: bonjour\nuser: my-app\n# new comment\npassword: changed\n";
    let updated = reencrypt(
        &existing,
        updated_clear,
        Format::Yaml,
        &identities("age-classic-2"),
    )
    .unwrap();

    assert_eq!(age_section(&updated), age_section(&existing));
    for key in ["age-classic-1", "age-classic-2"] {
        let clear = decrypt(&updated, Format::Yaml, &identities(key)).unwrap();
        assert_eq!(clear, updated_clear);
    }

    // The existing file is verified before anything is written.
    let tampered = existing.replacen("lastmodified: \"20", "lastmodified: \"19", 1);
    assert_eq!(
        reencrypt(
            &tampered,
            updated_clear,
            Format::Yaml,
            &identities("age-classic-1")
        ),
        Err(Error::MacMismatch)
    );
}
