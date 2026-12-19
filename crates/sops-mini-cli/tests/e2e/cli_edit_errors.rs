//! edit, the cases that write nothing or fail: an empty new file, an editor that fails, cannot be
//! started or is empty, a directory that does not exist, a path without a file name; and the
//! permissions of written files.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use crate::support::{Workspace, assert_success, recipient, stderr};

fn editor(workspace: &Workspace, name: &str, body: &str) -> String {
    let path = workspace.write(name, &format!("#!/bin/sh\n{body}\n"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path.to_string_lossy().into_owned()
}

fn mode(workspace: &Workspace, name: &str) -> u32 {
    fs::metadata(workspace.path(name))
        .unwrap()
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn cli_edit_errors() {
    let workspace = Workspace::new();
    let age = recipient("age-classic-1");
    let nothing = editor(&workspace, "nothing.sh", "true");

    // A new file left empty is not created.
    let output = workspace.run(
        None,
        &["edit", "--age", &age, "empty.yaml"],
        &[("EDITOR", &nothing)],
    );
    assert_success(&output);
    assert!(stderr(&output).contains("empty file, not created"));
    assert!(!workspace.path("empty.yaml").exists());

    // A path without a file name: the temporary file is named after the format.
    let record = editor(
        &workspace,
        "record.sh",
        "basename \"$1\" > \"$(dirname \"$0\")/seen.txt\"",
    );
    let output = workspace.run(
        None,
        &["edit", "--age", &age, "--input-type", "yaml", "missing/.."],
        &[("EDITOR", &record)],
    );
    assert_success(&output);
    assert!(stderr(&output).contains("empty file, not created"));
    assert!(workspace.read("seen.txt").contains("file.yaml"));

    // An editor that fails, one that cannot be started, an empty editor variable: nothing is written.
    let failing = editor(
        &workspace,
        "failing.sh",
        "printf 'a: 1\\n' > \"$1\"; exit 3",
    );
    for (editor, message) in [
        (failing.as_str(), "failed"),
        (
            "/nonexistent/editor",
            "cannot run the editor `/nonexistent/editor`",
        ),
        ("  ", "the editor variable is empty"),
    ] {
        let output = workspace.run(
            None,
            &["edit", "--age", &age, "new.yaml"],
            &[("SOPS_EDITOR", editor)],
        );
        assert_eq!(output.status.code(), Some(1), "{editor}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
        assert!(!workspace.path("new.yaml").exists());
    }

    // The editor gets its arguments from the variable (`code --wait` style).
    let with_argument = editor(&workspace, "argument.sh", "printf \"$1: 1\\n\" > \"$2\"");
    let command = format!("{with_argument} key");
    assert_success(&workspace.run(
        None,
        &["edit", "--age", &age, "arg.yaml"],
        &[("EDITOR", &command)],
    ));
    assert!(workspace.read("arg.yaml").contains("key: ENC[AES256_GCM,"));

    // A new file in a directory that does not exist: the error names the file.
    let create = editor(&workspace, "create.sh", "printf 'a: 1\\n' > \"$1\"");
    let output = workspace.run(
        None,
        &["edit", "--age", &age, "missing/new.yaml"],
        &[("EDITOR", &create)],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("missing/new.yaml"));

    // A created file is readable by its owner only; a rewritten file keeps its permissions; no
    // temporary file is left behind.
    assert_eq!(mode(&workspace, "arg.yaml"), 0o600);
    workspace.write("shared.yaml", "password: s3cret\n");
    fs::set_permissions(
        workspace.path("shared.yaml"),
        fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &age, "shared.yaml"], &[]));
    assert_eq!(mode(&workspace, "shared.yaml"), 0o640);
    let leftovers: Vec<_> = fs::read_dir(&workspace.dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
