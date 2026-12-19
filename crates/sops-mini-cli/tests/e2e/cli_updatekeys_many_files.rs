//! updatekeys on several files, a directory (searched recursively for sops files) or a pattern. Every
//! file is checked before any is written: one problem stops the command and changes nothing.

use std::os::unix::fs::symlink;

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

fn encrypt(workspace: &Workspace, file: &str, content: &str, recipients: &str) {
    workspace.write(file, content);
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", recipients, file], &[]));
}

fn listed(workspace: &Workspace, file: &str) -> String {
    stdout(&workspace.run(None, &["recipients", file], &[]))
}

#[test]
fn cli_updatekeys_many_files() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    encrypt(&workspace, "secrets/a.yaml", "a: 1\n", &first);
    encrypt(&workspace, "secrets/sub/b.json", "{\"b\": 2}\n", &first);
    encrypt(&workspace, "secrets/sub/c.bin", "binary content\n", &first);
    encrypt(&workspace, "secrets/.git/skipped.yaml", "s: 1\n", &first);
    encrypt(&workspace, "secrets/target/skipped.yaml", "s: 1\n", &first);
    workspace.write("secrets/clear.yaml", "clear: yes\n");
    workspace.write("secrets/vars.env", "A=1\n");
    symlink(
        workspace.path("secrets/a.yaml"),
        workspace.path("secrets/link.yaml"),
    )
    .unwrap();

    // A directory: its sops files, recursively; clear files, `.git`, `target` and links are skipped.
    let output = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "--add-age", &second, "secrets"],
        &[],
    );
    assert_success(&output);
    let both = format!("{first}\n{second}\n");
    for file in ["secrets/a.yaml", "secrets/sub/b.json", "secrets/sub/c.bin"] {
        assert_eq!(listed(&workspace, file), both, "{file}");
    }
    for file in ["secrets/.git/skipped.yaml", "secrets/target/skipped.yaml"] {
        assert_eq!(listed(&workspace, file), format!("{first}\n"), "{file}");
    }
    assert_eq!(workspace.read("secrets/clear.yaml"), "clear: yes\n");
    assert_eq!(workspace.read("secrets/vars.env"), "A=1\n");
    assert!(
        !stderr(&output).contains("link.yaml"),
        "{}",
        stderr(&output)
    );

    // A pattern, quoted: only the files it matches.
    let output = workspace.run(
        Some("age-classic-2"),
        &["updatekeys", "-y", "--rm-age", &first, "secrets/**/*.json"],
        &[],
    );
    assert_success(&output);
    assert!(stderr(&output).contains("new data key"));
    assert_eq!(
        listed(&workspace, "secrets/sub/b.json"),
        format!("{second}\n")
    );
    assert_eq!(listed(&workspace, "secrets/a.yaml"), both);

    // One file would fail (it does not have the key to remove): nothing is written.
    encrypt(&workspace, "secrets/d.yaml", "d: 4\n", &first);
    let before = workspace.read("secrets/a.yaml");
    let output = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "--rm-age", &second, "secrets"],
        &[],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains(&format!("secrets/d.yaml: {second} is not a recipient")),
        "{}",
        stderr(&output)
    );
    assert_eq!(workspace.read("secrets/a.yaml"), before);

    // A pattern matching a clear file is an error, as is a file given by name.
    for path in ["secrets/*.yaml", "secrets/clear.yaml"] {
        let output = workspace.run(
            Some("age-classic-1"),
            &[
                "updatekeys",
                "-y",
                "--add-age",
                &recipient("age-pq-1"),
                "--allow-mixed-pq",
                "secrets/a.yaml",
                path,
            ],
            &[],
        );
        assert_eq!(output.status.code(), Some(1), "{path}");
        assert!(
            stderr(&output).contains("secrets/clear.yaml: not a sops file"),
            "{}",
            stderr(&output)
        );
        assert_eq!(workspace.read("secrets/a.yaml"), before);
    }

    // Several files by name.
    let pq = recipient("age-pq-1");
    let output = workspace.run(
        Some("age-classic-1"),
        &[
            "updatekeys",
            "-y",
            "--allow-mixed-pq",
            "--add-age",
            &pq,
            "secrets/a.yaml",
            "secrets/d.yaml",
        ],
        &[],
    );
    assert_success(&output);
    assert_eq!(
        listed(&workspace, "secrets/a.yaml"),
        format!("{first}\n{second}\n{pq}\n")
    );
    assert_eq!(
        listed(&workspace, "secrets/d.yaml"),
        format!("{first}\n{pq}\n")
    );

    // Errors: a pattern without match, no sops file, --input-type with several files.
    for (command, message) in [
        (
            vec!["updatekeys", "-y", "--add-age", &pq, "nothing/*.yaml"],
            "no file matches",
        ),
        (
            vec!["updatekeys", "-y", "--add-age", &pq, "secrets/.git"],
            "no sops file found",
        ),
        (
            vec![
                "updatekeys",
                "-y",
                "--input-type",
                "yaml",
                "--add-age",
                &pq,
                "secrets",
            ],
            "--input-type only applies to a single file",
        ),
    ] {
        workspace.write("secrets/.git/skipped.yaml", "not: sops\n");
        let output = workspace.run(Some("age-classic-1"), &command, &[]);
        assert_eq!(output.status.code(), Some(1), "{command:?}");
        assert!(
            stderr(&output).contains(message),
            "{command:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn cli_updatekeys_pattern_in_the_current_directory() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    encrypt(&workspace, "top.yaml", "t: 1\n", &first);
    encrypt(&workspace, "sub/below.yaml", "b: 1\n", &first);
    let output = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "--add-age", &second, "*.yaml"],
        &[],
    );
    assert_success(&output);
    assert_eq!(
        listed(&workspace, "top.yaml"),
        format!("{first}\n{second}\n")
    );
    assert_eq!(listed(&workspace, "sub/below.yaml"), format!("{first}\n"));
}
