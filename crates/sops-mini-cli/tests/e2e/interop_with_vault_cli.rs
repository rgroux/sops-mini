//! `updatekeys` with OpenBao / Vault Transit keys, against a real server (`cargo xtask interop`, which
//! gives `BAO_ADDR` / `BAO_TOKEN` with a Transit key `transit/keys/sops`).

use std::env;

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

#[test]
#[ignore = "needs an OpenBao / Vault server: cargo xtask interop"]
fn interop_with_vault_cli_updatekeys() {
    let variable = |bao: &str, vault: &str| {
        env::var(bao)
            .or_else(|_| env::var(vault))
            .unwrap_or_else(|_| panic!("{bao} (or {vault}) is not set"))
    };
    let address = variable("BAO_ADDR", "VAULT_ADDR");
    let token = variable("BAO_TOKEN", "VAULT_TOKEN");
    let uri = format!("{}/v1/transit/keys/sops", address.trim_end_matches('/'));
    let token_env = [("BAO_TOKEN", token.as_str())];
    let age = recipient("age-classic-1");
    let key = Some("age-classic-1");
    let workspace = Workspace::new();
    workspace.write("s.yaml", "password: s3cret\n");
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "s.yaml"], &[]));

    // The Transit key is added, then cannot be added twice.
    let output = workspace.run(
        key,
        &["updatekeys", "-y", "--add-vault-transit", &uri, "s.yaml"],
        &token_env,
    );
    assert_success(&output);
    let listed = stdout(&workspace.run(None, &["recipients", "s.yaml"], &[]));
    assert_eq!(listed, format!("{age}\n{uri}\n"));
    let output = workspace.run(
        key,
        &["updatekeys", "-y", "--add-vault-transit", &uri, "s.yaml"],
        &token_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("is already a recipient"),
        "{}",
        stderr(&output)
    );

    // Without the age key, the file is read with the token alone.
    assert_success(&workspace.run(
        key,
        &["updatekeys", "-y", "--rm-age", &age, "s.yaml"],
        &token_env,
    ));
    let decrypted = workspace.run(None, &["decrypt", "s.yaml"], &token_env);
    assert_success(&decrypted);
    assert_eq!(stdout(&decrypted), "password: s3cret\n");

    // The Transit key is now the last recipient.
    let output = workspace.run(
        None,
        &["updatekeys", "-y", "--rm-vault-transit", &uri, "s.yaml"],
        &token_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("cannot remove the last recipient"),
        "{}",
        stderr(&output)
    );
}
