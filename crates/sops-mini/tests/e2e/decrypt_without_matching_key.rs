//! Without a matching identity, decryption fails with a clear error and an invalid key is reported
//! without its text.

use sops_mini::{Error, Format, Identities, decrypt};

use crate::support::{encrypted, identities};

#[test]
fn decrypt_without_matching_key() {
    assert_eq!(
        decrypt(
            &encrypted("01-flat"),
            Format::Yaml,
            &identities("age-classic-2")
        ),
        Err(Error::NoMatchingIdentity)
    );
    assert_eq!(
        decrypt(
            &encrypted("13-pq"),
            Format::Yaml,
            &identities("age-classic-1")
        ),
        Err(Error::NoMatchingIdentity)
    );
    assert_eq!(
        decrypt(&encrypted("01-flat"), Format::Yaml, &Identities::new()),
        Err(Error::NoMatchingIdentity)
    );
    let invalid = Identities::new().with_age("AGE-SECRET-KEY-1NOTAKEY");
    let error = decrypt(&encrypted("01-flat"), Format::Yaml, &invalid).unwrap_err();
    assert!(matches!(error, Error::InvalidKey { .. }));
    assert!(!error.to_string().contains("NOTAKEY"));
}
