//! `update_recipients` adds and removes recipients without touching the encrypted values.

use sops_mini::{Error, Format, Options, Recipients, decrypt, recipients, update_recipients};

use crate::support::{encrypted, identities, recipient};

/// Lines before the `sops` section (the encrypted values).
fn values(document: &str) -> &str {
    &document[..document.find("\nsops:\n").unwrap()]
}

#[test]
fn update_recipients_add_remove() {
    let existing = encrypted("01-flat");
    let expected = decrypt(&existing, Format::Yaml, &identities("age-classic-1")).unwrap();

    // Add classic-2.
    let both = Recipients::new()
        .with_age(recipient("age-classic-1"))
        .with_age(recipient("age-classic-2"));
    let added = update_recipients(
        &existing,
        Format::Yaml,
        &identities("age-classic-1"),
        &both,
        &Options::new(),
    )
    .unwrap();
    assert_eq!(values(&added), values(&existing));
    assert_eq!(recipients(&added, Format::Yaml).unwrap().age().len(), 2);
    for key in ["age-classic-1", "age-classic-2"] {
        assert_eq!(
            decrypt(&added, Format::Yaml, &identities(key)).unwrap(),
            expected
        );
    }

    // Remove classic-1.
    let only_second = Recipients::new().with_age(recipient("age-classic-2"));
    let removed = update_recipients(
        &added,
        Format::Yaml,
        &identities("age-classic-2"),
        &only_second,
        &Options::new(),
    )
    .unwrap();
    assert_eq!(
        decrypt(&removed, Format::Yaml, &identities("age-classic-1")),
        Err(Error::NoMatchingIdentity)
    );
    assert_eq!(
        decrypt(&removed, Format::Yaml, &identities("age-classic-2")).unwrap(),
        expected
    );

    // Adding a post-quantum recipient to a classic file needs the explicit opt-in.
    let mixed = Recipients::new()
        .with_age(recipient("age-classic-1"))
        .with_age(recipient("age-pq-1"));
    assert_eq!(
        update_recipients(
            &existing,
            Format::Yaml,
            &identities("age-classic-1"),
            &mixed,
            &Options::new()
        ),
        Err(Error::MixedPostQuantum)
    );

    // Moving a file to post-quantum only.
    let post_quantum = Recipients::new().with_age(recipient("age-pq-1"));
    let migrated = update_recipients(
        &existing,
        Format::Yaml,
        &identities("age-classic-1"),
        &post_quantum,
        &Options::new(),
    )
    .unwrap();
    assert_eq!(
        decrypt(&migrated, Format::Yaml, &identities("age-pq-1")).unwrap(),
        expected
    );
}
