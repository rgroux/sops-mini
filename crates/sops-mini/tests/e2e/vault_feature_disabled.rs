//! Without the `vault` feature, Vault keys are refused explicitly; age keys of the same file still work.
//! Run with `cargo test -p sops-mini` (in the workspace, the command-line crate enables the feature).

use sops_mini::{Error, Format, Identities, Options, Recipients, VaultKey, decrypt, encrypt};

use crate::support::{encrypted, identities};

#[test]
fn vault_feature_disabled() {
    let token = Identities::new().with_vault_token("reference-token");
    assert!(matches!(
        decrypt(&encrypted("17-vault"), Format::Yaml, &token),
        Err(Error::Unsupported { .. })
    ));
    assert!(
        decrypt(
            &encrypted("18-age-and-vault"),
            Format::Yaml,
            &identities("age-classic-1")
        )
        .is_ok()
    );

    let recipients =
        Recipients::new().with_vault(VaultKey::new("http://127.0.0.1:8200", "transit", "sops"));
    assert!(matches!(
        encrypt("a: 1\n", Format::Yaml, &recipients, &token, &Options::new()),
        Err(Error::Unsupported { .. })
    ));
}
