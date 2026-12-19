//! encrypt and decrypt: standard output, in place, standard input, JSON, TOML, recipients listing.

use crate::support::{Workspace, assert_success, recipient, stdout};

const CLEAR: &str = "# comment\nuser: salt\npassword: s3cret\n";

#[test]
fn cli_encrypt_decrypt() {
    let workspace = Workspace::new();
    workspace.write("secrets.yaml", CLEAR);
    let age = recipient("age-classic-1");

    // To standard output: the file is unchanged.
    let output = workspace.run(None, &["encrypt", "--age", &age, "secrets.yaml"], &[]);
    assert_success(&output);
    let encrypted = stdout(&output);
    assert!(encrypted.contains("password: ENC[AES256_GCM,") && !encrypted.contains("s3cret"));
    assert_eq!(workspace.read("secrets.yaml"), CLEAR);

    // In place, then decrypt to standard output and in place.
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "secrets.yaml"], &[]));
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "secrets.yaml"], &[]);
    assert_success(&output);
    assert_eq!(stdout(&output), CLEAR);

    let output = workspace.run(Some("age-classic-1"), &["recipients", "secrets.yaml"], &[]);
    assert_eq!(stdout(&output), format!("{age}\n"));

    assert_success(&workspace.run(
        Some("age-classic-1"),
        &["decrypt", "-i", "secrets.yaml"],
        &[],
    ));
    assert_eq!(workspace.read("secrets.yaml"), CLEAR);

    // Standard input needs --input-type.
    let output = workspace.run_with_input(
        None,
        &["encrypt", "--input-type", "yaml", "--age", &age, "-"],
        &[],
        CLEAR,
    );
    assert_success(&output);
    let output = workspace.run_with_input(
        Some("age-classic-1"),
        &["decrypt", "--input-type", "yaml", "-"],
        &[],
        &stdout(&output),
    );
    assert_eq!(stdout(&output), CLEAR);

    // JSON, detected from the name and written in the layout of sops.
    workspace.write("app.json", "{\"db\": {\"password\": \"s3cret\"}}");
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "app.json"], &[]));
    assert!(
        workspace
            .read("app.json")
            .contains("\t\t\"password\": \"ENC[AES256_GCM,")
    );
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "app.json"], &[]);
    assert_eq!(
        stdout(&output),
        "{\n\t\"db\": {\n\t\t\"password\": \"s3cret\"\n\t}\n}\n"
    );

    // TOML, post-quantum key, key given in SOPS_AGE_KEY.
    workspace.write("app.toml", "[db]\npassword = \"s3cret\"\n");
    let pq = recipient("age-pq-1");
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &pq, "app.toml"], &[]));
    let key = std::fs::read_to_string(crate::support::key_file("age-pq-1")).unwrap();
    let output = workspace.run(None, &["decrypt", "app.toml"], &[("SOPS_AGE_KEY", &key)]);
    assert_eq!(stdout(&output), "[db]\npassword = \"s3cret\"\n");
}
