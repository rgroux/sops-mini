use super::{Recipients, VaultKey};

#[test]
fn builder_keeps_order() {
    let recipients = Recipients::new()
        .with_age("age1first")
        .with_vault(VaultKey::new("https://vault:8200", "transit", "sops"))
        .with_age("age1pq1second");
    assert_eq!(recipients.age(), ["age1first", "age1pq1second"]);
    assert_eq!(recipients.vault()[0].key_name(), "sops");
    assert!(!recipients.is_empty());
    assert!(Recipients::new().is_empty());
}

#[test]
fn without_removes_every_occurrence() {
    let key = VaultKey::new("https://vault:8200", "transit", "sops");
    let recipients = Recipients::new()
        .with_age("age1a")
        .with_age("age1b")
        .with_age("age1a")
        .with_vault(key.clone())
        .without_age("age1a")
        .without_age("age1absent")
        .without_vault(&key);
    assert_eq!(recipients.age(), ["age1b"]);
    assert_eq!(recipients.vault(), &[] as &[VaultKey]);
}

#[test]
fn vault_uri_is_parsed_like_sops() {
    let key = VaultKey::from_uri("http://127.0.0.1:8200/v1/transit/keys/sops").unwrap();
    assert_eq!(
        (key.address(), key.engine_path(), key.key_name()),
        ("http://127.0.0.1:8200", "transit", "sops")
    );
    for invalid in [
        "vault:8200/v1/transit/keys/sops",
        "https://vault:8200/transit/keys/sops",
        "https://vault:8200/v1/transit/sops",
        "https://vault:8200/v1//keys/sops",
        "https://vault:8200/v1/transit/keys/",
    ] {
        assert!(VaultKey::from_uri(invalid).is_err(), "{invalid}");
    }
}
