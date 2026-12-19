//! updatekeys: removing a recipient, the recipients given on the command line, Vault keys shown in
//! the change, the answers to the confirmation, a file that is not a sops file.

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

    // A Vault key of `.sops.yaml` is shown as its URI; no answer (end of input) changes nothing.
    workspace.write(
        ".sops.yaml",
        &format!(
            "creation_rules:\n  - age: {first}\n    hc_vault_transit_uri: http://127.0.0.1:8299/v1/transit/keys/sops\n"
        ),
    );
    let output = workspace.run(Some("age-classic-1"), &["updatekeys", "secrets.yaml"], &[]);
    assert_success(&output);
    assert!(stderr(&output).contains("+ http://127.0.0.1:8299/v1/transit/keys/sops"));
    assert!(stderr(&output).contains("Recipients not changed."));

    // Not a sops file.
    workspace.write("clear.yaml", "a: 1\n");
    let output = workspace.run(None, &["updatekeys", "-y", "clear.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("not a sops file"));
}
