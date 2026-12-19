//! Binary files: any bytes through encrypt, decrypt (file and standard input) and edit.

use crate::support::{Workspace, assert_success, recipient};

/// Bytes that are not UTF-8.
const CONTENT: &[u8] = b"key\x00\xff\xfe\r\nend";

#[test]
fn cli_binary() {
    let workspace = Workspace::new();
    let age = recipient("age-classic-1");
    std::fs::write(workspace.path("server.key"), CONTENT).unwrap();

    // Detected from the name (no YAML, JSON or TOML extension); written in the JSON envelope of sops.
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "server.key"], &[]));
    assert!(
        workspace
            .read("server.key")
            .starts_with("{\n\t\"data\": \"ENC[AES256_GCM,")
    );
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "server.key"], &[]);
    assert_success(&output);
    assert_eq!(output.stdout, CONTENT);

    // Standard input needs the type.
    let encrypted = workspace.read("server.key");
    let output = workspace.run_with_input(
        Some("age-classic-1"),
        &["decrypt", "--input-type", "binary", "-"],
        &[],
        &encrypted,
    );
    assert_eq!(output.stdout, CONTENT);

    // In place: the original bytes come back.
    assert_success(&workspace.run(Some("age-classic-1"), &["decrypt", "-i", "server.key"], &[]));
    assert_eq!(
        std::fs::read(workspace.path("server.key")).unwrap(),
        CONTENT
    );

    #[cfg(unix)]
    edit(&workspace, &age);
}

/// edit appends bytes to a binary file with a shell script as the editor.
#[cfg(unix)]
fn edit(workspace: &Workspace, age: &str) {
    use std::os::unix::fs::PermissionsExt as _;

    let script = workspace.write("append.sh", "#!/bin/sh\nprintf '\\001\\002' >> \"$1\"\n");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let editor = script.to_string_lossy().into_owned();
    std::fs::write(workspace.path("blob.bin"), CONTENT).unwrap();
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", age, "blob.bin"], &[]));
    assert_success(&workspace.run(
        Some("age-classic-1"),
        &["edit", "blob.bin"],
        &[("EDITOR", &editor)],
    ));
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "blob.bin"], &[]);
    assert_eq!(output.stdout, [CONTENT, b"\x01\x02"].concat());
}
