//! edit: an existing file keeps its data key and recipients; a missing file is created; an unchanged
//! file is not rewritten. The editor is a small shell script.

use std::os::unix::fs::PermissionsExt as _;

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

/// Writes an executable editor script that runs `body` with the file as `$1`.
fn editor(workspace: &Workspace, name: &str, body: &str) -> String {
    let path = workspace.write(name, &format!("#!/bin/sh\n{body}\n"));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn cli_edit() {
    let workspace = Workspace::new();
    let age = recipient("age-classic-1");

    // Creation of a missing file.
    let create = editor(
        &workspace,
        "create.sh",
        "printf 'greeting: hello\\n' > \"$1\"",
    );
    let output = workspace.run(
        Some("age-classic-1"),
        &["edit", "--age", &age, "new.yaml"],
        &[("EDITOR", &create)],
    );
    assert_success(&output);
    assert!(
        workspace
            .read("new.yaml")
            .contains("greeting: ENC[AES256_GCM,")
    );

    // Modification: the wrapped data key is unchanged.
    let before = workspace.read("new.yaml");
    let enc_block = |text: &str| {
        text[text.find("    age:").unwrap()..text.find("    lastmodified").unwrap()].to_owned()
    };
    let modify = editor(&workspace, "modify.sh", "sed -i 's/hello/bonjour/' \"$1\"");
    assert_success(&workspace.run(
        Some("age-classic-1"),
        &["edit", "new.yaml"],
        &[("SOPS_EDITOR", &modify)],
    ));
    let after = workspace.read("new.yaml");
    assert_eq!(enc_block(&after), enc_block(&before));
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "new.yaml"], &[]);
    assert_eq!(stdout(&output), "greeting: bonjour\n");

    // No change: the file is not rewritten.
    let nothing = editor(&workspace, "nothing.sh", "true");
    let output = workspace.run(
        Some("age-classic-1"),
        &["edit", "new.yaml"],
        &[("EDITOR", &nothing)],
    );
    assert!(stderr(&output).contains("has not changed"));
    assert_eq!(workspace.read("new.yaml"), after);
}
