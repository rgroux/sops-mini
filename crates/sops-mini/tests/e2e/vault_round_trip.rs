//! OpenBao / Vault Transit (feature `vault`), against the fake server: files written by sops are read,
//! files written by sops-mini have the sops layout, tokens are checked.

use sops_mini::{
    Error, Format, Identities, Options, Recipients, VaultKey, decrypt, encrypt, update_recipients,
};

use crate::support::{assert_same_document, encrypted, identities, recipient, reference};
use crate::vault_mock::{self, REFERENCE_ADDRESS, TOKEN};

#[test]
fn vault_round_trip() {
    let address = vault_mock::start();
    let token = Identities::new().with_vault_token(TOKEN);

    // Files written by sops: the Vault address is not authenticated, it is pointed at the fake server.
    for case in ["17-vault", "18-age-and-vault"] {
        let file = encrypted(case).replace(REFERENCE_ADDRESS, &address);
        let clear =
            decrypt(&file, Format::Yaml, &token).unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_same_document(&clear, &reference(&format!("decrypted/{case}.yaml")), case);
    }

    // Written by sops-mini.
    let key = VaultKey::from_uri(&format!("{address}/v1/transit/keys/sops")).unwrap();
    let recipients = Recipients::new().with_vault(key);
    let clear = reference("clear/02-nested.yaml");
    let file = encrypt(&clear, Format::Yaml, &recipients, &token, &Options::new()).unwrap();
    assert!(file.contains("\n    hc_vault:\n        - created_at: \""));
    assert!(file.contains("\n          engine_path: transit\n          key_name: sops\n"));
    assert_same_document(
        &decrypt(&file, Format::Yaml, &token).unwrap(),
        &clear,
        "sops-mini",
    );

    // Wrong or missing token.
    let wrong = Identities::new().with_vault_token("wrong");
    assert!(matches!(
        decrypt(&file, Format::Yaml, &wrong),
        Err(Error::Vault { .. })
    ));
    assert_eq!(
        decrypt(&file, Format::Yaml, &Identities::new()),
        Err(Error::NoMatchingIdentity)
    );

    // Adding an age recipient keeps the Vault entry (no new Vault call for it).
    let both = recipients.with_age(recipient("age-classic-1"));
    let shared = update_recipients(&file, Format::Yaml, &token, &both, &Options::new()).unwrap();
    let vault_entry =
        |document: &str| document[document.find("    hc_vault:").unwrap()..].to_owned();
    assert_eq!(
        vault_entry(&shared).lines().take(6).collect::<Vec<_>>(),
        vault_entry(&file).lines().take(6).collect::<Vec<_>>()
    );
    assert_same_document(
        &decrypt(&shared, Format::Yaml, &identities("age-classic-1")).unwrap(),
        &clear,
        "age after update",
    );
}
