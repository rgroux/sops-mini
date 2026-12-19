//! `rotate` encrypts every value again with a new data key, for the given recipients.

use sops_mini::{
    Error, Format, Options, Recipients, decrypt, recipients, reencrypt, rotate, update_recipients,
};

use crate::support::{encrypted, identities, recipient};

/// Lines before the `sops` section (the encrypted values).
fn values(document: &str) -> &str {
    &document[..document.find("\nsops:\n").unwrap()]
}

#[test]
fn rotate_data_key() {
    let existing = encrypted("01-flat");
    let expected = decrypt(&existing, Format::Yaml, &identities("age-classic-1")).unwrap();
    let both = Recipients::new()
        .with_age(recipient("age-classic-1"))
        .with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &existing,
        Format::Yaml,
        &identities("age-classic-1"),
        &both,
        &Options::new(),
    )
    .unwrap();

    let second_only = both.clone().without_age(&recipient("age-classic-1"));
    let rotated = rotate(
        &shared,
        Format::Yaml,
        &identities("age-classic-2"),
        &second_only,
        &Options::new(),
    )
    .unwrap();
    assert_ne!(values(&rotated), values(&shared));
    assert_eq!(recipients(&rotated, Format::Yaml).unwrap(), second_only);
    assert_eq!(
        decrypt(&rotated, Format::Yaml, &identities("age-classic-2")).unwrap(),
        expected
    );
    assert_eq!(
        decrypt(&rotated, Format::Yaml, &identities("age-classic-1")),
        Err(Error::NoMatchingIdentity)
    );

    // The next versions of the file keep the new data key.
    let edited = reencrypt(
        &rotated,
        "key: changed\n",
        Format::Yaml,
        &identities("age-classic-2"),
    )
    .unwrap();
    assert_eq!(
        decrypt(&edited, Format::Yaml, &identities("age-classic-1")),
        Err(Error::NoMatchingIdentity)
    );
}

#[test]
fn rotate_keeps_the_encryption_rule() {
    let existing = encrypted("20-encrypted-regex");
    let key = identities("age-classic-1");
    let expected = decrypt(&existing, Format::Yaml, &key).unwrap();
    let same = recipients(&existing, Format::Yaml).unwrap();
    let rotated = rotate(&existing, Format::Yaml, &key, &same, &Options::new()).unwrap();
    assert_eq!(decrypt(&rotated, Format::Yaml, &key).unwrap(), expected);
    let rule = |document: &str| {
        document
            .lines()
            .find_map(|line| line.trim_start().strip_prefix("encrypted_regex:"))
            .map(|pattern| pattern.trim().trim_matches('"').to_owned())
    };
    assert!(rule(&existing).is_some());
    assert_eq!(rule(&rotated), rule(&existing));
}

#[test]
fn rotate_needs_a_recipient() {
    let existing = encrypted("01-flat");
    assert_eq!(
        rotate(
            &existing,
            Format::Yaml,
            &identities("age-classic-1"),
            &Recipients::new(),
            &Options::new(),
        ),
        Err(Error::NoRecipient)
    );
}
