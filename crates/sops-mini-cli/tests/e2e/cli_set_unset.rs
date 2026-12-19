//! `set` and `unset`: one value changed in place, same data key, comments and rules kept.

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

/// The `sops` section: recipients and wrapped data key.
fn age_section(document: &str) -> String {
    let start = document.find("    age:").unwrap();
    document[start..document.find("    lastmodified:").unwrap()].to_owned()
}

#[test]
fn cli_set_unset_yaml() {
    let workspace = Workspace::new();
    let first = recipient("age-classic-1");
    workspace.write(
        "s.yaml",
        "# Database\ndb:\n    password: old # the secret\n    host_unencrypted: localhost\nlist:\n    - a\n    - b\n",
    );
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &first, "s.yaml"], &[]));
    let before = workspace.read("s.yaml");
    let key = Some("age-classic-1");

    let output = workspace.run_with_input(
        key,
        &["set", "--key", "db.password", "--value-stdin", "s.yaml"],
        &[],
        "n3w s3cret\n",
    );
    assert_success(&output);
    let after = workspace.read("s.yaml");
    assert_eq!(age_section(&after), age_section(&before), "same data key");
    assert!(after.contains("# Database"), "{after}");
    assert!(!after.contains("n3w s3cret"), "{after}");

    assert_success(&workspace.run(
        key,
        &[
            "set", "--key", "db.port", "--value", "5432", "--json", "s.yaml",
        ],
        &[],
    ));
    assert_success(&workspace.run(
        key,
        &[
            "set",
            "--key",
            "db.host_unencrypted",
            "--value",
            "db.example.org",
            "s.yaml",
        ],
        &[],
    ));
    assert_success(&workspace.run(key, &["unset", "--key", "list[0]", "s.yaml"], &[]));
    let after = workspace.read("s.yaml");
    assert!(
        after.contains("host_unencrypted: db.example.org"),
        "{after}"
    );
    let decrypted = stdout(&workspace.run(key, &["decrypt", "s.yaml"], &[]));
    assert_eq!(
        decrypted,
        "# Database\ndb:\n    password: n3w s3cret # the secret\n    host_unencrypted: db.example.org\n    port: 5432\nlist:\n    - b\n"
    );

    errors_write_nothing(&workspace);
}

/// Errors: nothing is written.
fn errors_write_nothing(workspace: &Workspace) {
    let key = Some("age-classic-1");
    let before = workspace.read("s.yaml");
    for (arguments, message) in [
        (
            vec!["unset", "--key", "db.missing"],
            "s.yaml: db.missing: not found",
        ),
        (
            vec!["set", "--key", "db.password.x", "--value", "1"],
            "db.password: not a map",
        ),
        (
            vec!["set", "--key", "db", "--value", "{", "--json"],
            "not valid JSON",
        ),
        (
            vec!["set", "--key", "a..b", "--value", "1"],
            "invalid key path",
        ),
    ] {
        let mut command = arguments.clone();
        command.push("s.yaml");
        let output = workspace.run(key, &command, &[]);
        assert_eq!(output.status.code(), Some(1), "{command:?}");
        assert!(
            stderr(&output).contains(message),
            "{command:?}: {}",
            stderr(&output)
        );
        assert_eq!(workspace.read("s.yaml"), before);
    }
    for command in [
        &["set", "--key", "a", "s.yaml"][..],
        &["set", "--value", "1", "s.yaml"],
        &[
            "set",
            "--key",
            "a",
            "--value",
            "1",
            "--value-stdin",
            "s.yaml",
        ],
        &["unset", "s.yaml"],
        &["unset", "--key", "a", "--value", "1", "s.yaml"],
    ] {
        assert_eq!(
            workspace.run(key, command, &[]).status.code(),
            Some(2),
            "{command:?}"
        );
    }
}

#[test]
fn cli_set_unset_json_toml_binary() {
    let workspace = Workspace::new();
    let first = recipient("age-classic-1");
    let key = Some("age-classic-1");
    workspace.write("s.json", "{\"b\": 1, \"a\": {\"x\": \"y\"}}\n");
    workspace.write("s.toml", "# Settings\n[db]\npassword = \"old\"\n");
    workspace.write("s.bin", "binary\n");
    for file in ["s.json", "s.toml", "s.bin"] {
        assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &first, file], &[]));
    }

    // One final new line of standard input is removed, with its carriage return.
    assert_success(&workspace.run_with_input(
        key,
        &["set", "--key", "a.x", "--value-stdin", "s.json"],
        &[],
        "z\r\n",
    ));
    assert_success(&workspace.run(key, &["unset", "--key", "b", "s.json"], &[]));
    let decrypted = stdout(&workspace.run(key, &["decrypt", "s.json"], &[]));
    assert_eq!(decrypted, "{\n\t\"a\": {\n\t\t\"x\": \"z\"\n\t}\n}\n");

    assert_success(&workspace.run(
        key,
        &["set", "--key", "db.password", "--value", "new", "s.toml"],
        &[],
    ));
    let decrypted = stdout(&workspace.run(key, &["decrypt", "s.toml"], &[]));
    assert_eq!(decrypted, "# Settings\n[db]\npassword = \"new\"\n");

    let output = workspace.run(key, &["set", "--key", "a", "--value", "b", "-"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("standard input cannot be used"),
        "{}",
        stderr(&output)
    );

    let output = workspace.run(key, &["set", "--key", "a", "--value", "b", "s.bin"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("binary file"),
        "{}",
        stderr(&output)
    );
}
