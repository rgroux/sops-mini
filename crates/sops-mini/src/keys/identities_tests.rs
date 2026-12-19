use super::Identities;

#[test]
fn keys_are_kept_and_hidden() {
    let identities = Identities::new()
        .with_age("AGE-SECRET-KEY-1SECRET")
        .with_vault_token("hvs.token");
    assert_eq!(identities.age(), ["AGE-SECRET-KEY-1SECRET"]);
    assert_eq!(identities.vault_token(), Some("hvs.token"));

    let shown = format!("{identities:?}");
    assert!(!shown.contains("SECRET"));
    assert!(!shown.contains("hvs.token"));
    assert!(shown.contains("<1 redacted>"));
}

#[test]
fn no_token_is_shown_as_none() {
    let shown = format!("{:?}", Identities::new());
    assert!(shown.contains("vault_token: None"), "{shown}");
}
