//! Errors: exit codes (1 for a failed command, 2 for invalid arguments), clear messages, no secret in
//! the output.

use crate::support::{Workspace, recipient, stderr};

#[test]
fn cli_errors() {
    let workspace = Workspace::new();
    workspace.write("secrets.yaml", "password: s3cret\n");
    let age = recipient("age-classic-1");

    // Invalid arguments.
    let output = workspace.run(None, &["rotate", "secrets.yaml"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unknown command"));

    // No recipient and no .sops.yaml.
    let output = workspace.run(None, &["encrypt", "secrets.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no recipient"));

    // Wrong key: the clear value never appears.
    assert!(
        workspace
            .run(None, &["encrypt", "-i", "--age", &age, "secrets.yaml"], &[])
            .status
            .success()
    );
    let output = workspace.run(Some("age-classic-2"), &["decrypt", "secrets.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("no identity can decrypt the data key"));
    assert!(!stderr(&output).contains("s3cret"));

    // Formats outside the scope.
    workspace.write("data.ini", "[a]\nb = 1\n");
    let output = workspace.run(None, &["encrypt", "--age", &age, "data.ini"], &[]);
    assert!(stderr(&output).contains("INI format"));

    // Mixed post-quantum and classic recipients need the option.
    let both = format!("{age},{}", recipient("age-pq-1"));
    workspace.write("mixed.yaml", "a: 1\n");
    let output = workspace.run(None, &["encrypt", "--age", &both, "mixed.yaml"], &[]);
    assert!(stderr(&output).contains("post-quantum and classic"));
    let output = workspace.run(
        None,
        &["encrypt", "--allow-mixed-pq", "--age", &both, "mixed.yaml"],
        &[],
    );
    assert!(output.status.success());
}
