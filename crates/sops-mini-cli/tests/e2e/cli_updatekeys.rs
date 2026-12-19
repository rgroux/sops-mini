//! updatekeys: removing a recipient, the recipients given on the command line, the answers to the
//! confirmation, a Vault key that cannot be used, a file that is not a sops file.

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

#[test]
fn cli_updatekeys() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    let both = format!("{first},{second}");
    workspace.write("secrets.yaml", "password: s3cret\n");
    assert_success(&workspace.run(
        None,
        &["encrypt", "-i", "--age", &both, "secrets.yaml"],
        &[],
    ));

    // Recipients from the command line: the second key is removed after a "yes".
    let output = workspace.run_with_input(
        Some("age-classic-1"),
        &["updatekeys", "--age", &first, "secrets.yaml"],
        &[],
        "yes\n",
    );
    assert_success(&output);
    assert!(stderr(&output).contains(&format!("- {second}")));
    assert!(stderr(&output).contains("recipients updated"));
    assert_eq!(
        stdout(&workspace.run(None, &["recipients", "secrets.yaml"], &[])),
        format!("{first}\n")
    );
    let output = workspace.run(Some("age-classic-2"), &["decrypt", "secrets.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));

    // A recipient of `.sops.yaml` is shown before the question; no answer (end of input) changes
    // nothing.
    workspace.write(
        ".sops.yaml",
        &format!("creation_rules:\n  - age: {first},{second}\n"),
    );
    let before = workspace.read("secrets.yaml");
    let output = workspace.run(Some("age-classic-1"), &["updatekeys", "secrets.yaml"], &[]);
    assert_success(&output);
    assert!(stderr(&output).contains(&format!("+ {second}")));
    assert!(stderr(&output).contains("Recipients not changed."));
    assert_eq!(workspace.read("secrets.yaml"), before);

    // Every change is computed before the question: a Vault key that cannot be used (no token) is an
    // error naming the file, and nothing is written.
    workspace.write(
        ".sops.yaml",
        &format!(
            "creation_rules:\n  - age: {first}\n    hc_vault_transit_uri: http://127.0.0.1:8299/v1/transit/keys/sops\n"
        ),
    );
    let output = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "secrets.yaml"],
        &[],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("secrets.yaml: OpenBao / Vault Transit error"),
        "{}",
        stderr(&output)
    );
    assert_eq!(workspace.read("secrets.yaml"), before);

    // Not a sops file.
    workspace.write("clear.yaml", "a: 1\n");
    let output = workspace.run(None, &["updatekeys", "-y", "clear.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not a sops file"));
}
