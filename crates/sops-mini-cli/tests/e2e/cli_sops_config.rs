//! `.sops.yaml`: recipients chosen by path, `updatekeys` adding and removing recipients.

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

#[test]
fn cli_sops_config() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    workspace.write(
        ".sops.yaml",
        &format!("creation_rules:\n  - path_regex: prod/.*\\.yaml$\n    age: {first},{second}\n  - age: {first}\n"),
    );
    workspace.write("prod/db.yaml", "password: prod\n");
    workspace.write("dev.yaml", "password: dev\n");

    assert_success(&workspace.run(None, &["encrypt", "-i", "prod/db.yaml"], &[]));
    assert_success(&workspace.run(None, &["encrypt", "-i", "dev.yaml"], &[]));
    let listed = stdout(&workspace.run(None, &["recipients", "prod/db.yaml"], &[]));
    assert_eq!(listed, format!("{first}\n{second}\n"));
    let listed = stdout(&workspace.run(None, &["recipients", "dev.yaml"], &[]));
    assert_eq!(listed, format!("{first}\n"));

    // The rule of dev files gains the second key: updatekeys shows the change and applies it.
    workspace.write(
        ".sops.yaml",
        &format!("creation_rules:\n  - age: {first},{second}\n"),
    );
    let refused = workspace.run_with_input(
        Some("age-classic-1"),
        &["updatekeys", "dev.yaml"],
        &[],
        "n\n",
    );
    assert_success(&refused);
    assert!(stderr(&refused).contains(&format!("+ {second}")));
    assert_eq!(
        stdout(&workspace.run(None, &["recipients", "dev.yaml"], &[])),
        format!("{first}\n")
    );

    assert_success(&workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "dev.yaml"],
        &[],
    ));
    let output = workspace.run(Some("age-classic-2"), &["decrypt", "dev.yaml"], &[]);
    assert_eq!(stdout(&output), "password: dev\n");

    let again = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "dev.yaml"],
        &[],
    );
    assert!(stderr(&again).contains("already up to date"));
}
