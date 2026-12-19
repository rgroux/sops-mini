//! Key lookup as sops does it: `SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE`, the user configuration file
//! (`$XDG_CONFIG_HOME/sops/age/keys.txt`, else `~/.config/sops/age/keys.txt`) and the OpenBao / Vault
//! token.

use crate::support::{Workspace, assert_success, key_file, recipient, stderr, stdout};

const CLEAR: &str = "password: s3cret\n";

#[test]
fn cli_key_lookup() {
    let workspace = Workspace::new();
    workspace.write("secrets.yaml", CLEAR);
    let age = recipient("age-classic-1");
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "secrets.yaml"], &[]));
    let key = std::fs::read_to_string(key_file("age-classic-1")).unwrap();

    // No key anywhere.
    let output = workspace.run(None, &["decrypt", "secrets.yaml"], &[]);
    assert!(stderr(&output).contains("no identity can decrypt the data key"));

    // `~/.config/sops/age/keys.txt` (HOME is the workspace).
    workspace.write(".config/sops/age/keys.txt", &key);
    let output = workspace.run(None, &["decrypt", "secrets.yaml"], &[]);
    assert_success(&output);
    assert_eq!(stdout(&output), CLEAR);
    std::fs::remove_dir_all(workspace.path(".config")).unwrap();

    // `$XDG_CONFIG_HOME/sops/age/keys.txt` takes the place of `~/.config`.
    workspace.write("xdg/sops/age/keys.txt", &key);
    let xdg = workspace.path("xdg");
    let output = workspace.run(
        None,
        &["decrypt", "secrets.yaml"],
        &[("XDG_CONFIG_HOME", xdg.to_str().unwrap())],
    );
    assert_eq!(stdout(&output), CLEAR);

    // A key file that does not exist is an error naming the file.
    let output = workspace.run(
        None,
        &["decrypt", "secrets.yaml"],
        &[("SOPS_AGE_KEY_FILE", "missing-keys.txt")],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("missing-keys.txt"));

    // An OpenBao / Vault token (variable or `~/.vault-token`) does not get in the way of age keys, and is never
    // printed.
    workspace.write(".vault-token", "token-from-file\n");
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "secrets.yaml"], &[]);
    assert_eq!(stdout(&output), CLEAR);
    let output = workspace.run(
        Some("age-classic-2"),
        &["decrypt", "secrets.yaml"],
        &[("VAULT_TOKEN", "token-from-env")],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(!stderr(&output).contains("token-from"));

    // `--vault-transit` needs a token: `BAO_TOKEN` or `VAULT_TOKEN` is found, and the request then
    // goes to the (unreachable) server.
    std::fs::remove_file(workspace.path(".vault-token")).unwrap();
    workspace.write("new.yaml", CLEAR);
    let uri = "http://127.0.0.1:9/v1/transit/keys/sops";
    let output = workspace.run(None, &["encrypt", "--vault-transit", uri, "new.yaml"], &[]);
    assert!(
        stderr(&output).contains("a token is needed"),
        "{}",
        stderr(&output)
    );
    for variable in ["BAO_TOKEN", "VAULT_TOKEN"] {
        let output = workspace.run(
            None,
            &["encrypt", "--vault-transit", uri, "new.yaml"],
            &[(variable, "token-from-env")],
        );
        assert!(
            stderr(&output).contains("cannot reach the Transit server"),
            "{}",
            stderr(&output)
        );
        assert!(!stderr(&output).contains("token-from"));
    }
    // The option name of sops is not accepted.
    let output = workspace.run(
        None,
        &["encrypt", "--hc-vault-transit", uri, "new.yaml"],
        &[],
    );
    assert_eq!(output.status.code(), Some(2));
}
