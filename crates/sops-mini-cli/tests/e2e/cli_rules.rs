//! Encryption rules from the command line and from `.sops.yaml`: only the chosen values are encrypted,
//! the command line wins, and later commands keep the rule of the file.

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

const CLEAR: &str = "db:\n  host: db.local\n  password: s3cret\n";

#[test]
fn cli_rules() {
    let workspace = Workspace::new();
    let age = recipient("age-classic-1");

    // Command line.
    workspace.write("flag.yaml", CLEAR);
    assert_success(&workspace.run(
        None,
        &[
            "encrypt",
            "-i",
            "--age",
            &age,
            "--encrypted-regex",
            "^password$",
            "flag.yaml",
        ],
        &[],
    ));
    let file = workspace.read("flag.yaml");
    assert!(file.contains("  host: db.local\n  password: ENC[AES256_GCM,"));
    assert!(file.contains("encrypted_regex: \"^password$\""));
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "flag.yaml"], &[]);
    assert_eq!(stdout(&output), CLEAR);

    // `.sops.yaml`, and the command line over it.
    workspace.write(
        ".sops.yaml",
        &format!("creation_rules:\n  - age: {age}\n    unencrypted_regex: ^host$\n"),
    );
    workspace.write("config.yaml", CLEAR);
    assert_success(&workspace.run(None, &["encrypt", "-i", "config.yaml"], &[]));
    assert!(
        workspace
            .read("config.yaml")
            .contains("unencrypted_regex: \"^host$\"")
    );
    workspace.write("override.yaml", CLEAR);
    assert_success(&workspace.run(
        None,
        &[
            "encrypt",
            "-i",
            "--encrypted-regex",
            "^nothing$",
            "override.yaml",
        ],
        &[],
    ));
    let file = workspace.read("override.yaml");
    assert!(file.contains("  password: s3cret\n") && file.contains("^nothing$"));

    // updatekeys keeps the rule of the file.
    let second = recipient("age-classic-2");
    workspace.write(
        ".sops.yaml",
        &format!("creation_rules:\n  - age: {age},{second}\n"),
    );
    assert_success(&workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "config.yaml"],
        &[],
    ));
    let file = workspace.read("config.yaml");
    assert!(file.contains("  host: db.local\n") && file.contains("unencrypted_regex"));
    let output = workspace.run(Some("age-classic-2"), &["decrypt", "config.yaml"], &[]);
    assert_eq!(stdout(&output), CLEAR);

    // An invalid pattern stops before writing.
    workspace.write("bad.yaml", CLEAR);
    let output = workspace.run(
        None,
        &[
            "encrypt",
            "-i",
            "--age",
            &age,
            "--encrypted-regex",
            "(",
            "bad.yaml",
        ],
        &[],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("invalid encryption rule"));
    assert_eq!(workspace.read("bad.yaml"), CLEAR);
}
