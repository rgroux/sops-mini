//! Encryption refuses what it must: no recipient, invalid recipient, mixed post-quantum and classic
//! recipients (unless allowed), an already encrypted document.

use sops_mini::{Error, Format, Identities, Options, Recipients, VaultKey, encrypt};

use crate::support::{encrypted, recipient};

fn try_encrypt(recipients: &Recipients, options: &Options) -> Result<String, Error> {
    encrypt(
        "a: 1\n",
        Format::Yaml,
        recipients,
        &Identities::new(),
        options,
    )
}

#[test]
fn encrypt_refusals() {
    assert_eq!(
        try_encrypt(&Recipients::new(), &Options::new()),
        Err(Error::NoRecipient)
    );

    let invalid = Recipients::new().with_age("age1notakey");
    assert_eq!(
        try_encrypt(&invalid, &Options::new()),
        Err(Error::InvalidKey {
            what: "age recipient #1".to_owned()
        })
    );

    let mixed = Recipients::new()
        .with_age(recipient("age-classic-1"))
        .with_age(recipient("age-pq-1"));
    assert_eq!(
        try_encrypt(&mixed, &Options::new()),
        Err(Error::MixedPostQuantum)
    );
    assert!(try_encrypt(&mixed, &Options::new().with_allow_mixed_pq(true)).is_ok());

    let vault =
        Recipients::new().with_vault(VaultKey::new("https://vault:8200", "transit", "sops"));
    assert!(matches!(
        try_encrypt(&vault, &Options::new()),
        Err(Error::Vault { .. })
    ));

    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    assert_eq!(
        encrypt(
            &encrypted("01-flat"),
            Format::Yaml,
            &recipients,
            &Identities::new(),
            &Options::new()
        ),
        Err(Error::AlreadyEncrypted)
    );
}
