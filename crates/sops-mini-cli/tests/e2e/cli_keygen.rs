//! keygen: shows a key without writing it, creates the key file of the user (`--save`), adds keys at its end without touching the others,
//! corrects its permissions, and refuses a file that does not hold age keys.

use crate::support::{Workspace, assert_success, key_file, recipient, stderr, stdout};

const KEYS: &str = ".config/sops/age/keys.txt";
const CLEAR: &str = "password: s3cret\n";

/// Without `--save` and file: the whole key on standard output, nothing written.
#[test]
fn cli_keygen_shows_the_key() {
    let workspace = Workspace::new();
    for (arguments, public, secret) in [
        (&["keygen"][..], "age1pq1", "AGE-SECRET-KEY-PQ-1"),
        (&["keygen", "--classic"], "age1", "AGE-SECRET-KEY-1"),
    ] {
        let output = workspace.run(None, arguments, &[]);
        assert_success(&output);
        let key = stdout(&output);
        let lines: Vec<&str> = key.lines().collect();
        assert_eq!(lines.len(), 2);
        let shown = lines[0].strip_prefix("# public key: ").unwrap();
        assert!(shown.starts_with(public), "{shown}");
        assert!(lines[1].starts_with(secret));
        let warning = stderr(&output);
        assert!(warning.contains("not saved"), "{warning}");
        assert!(warning.contains("--save"), "{warning}");
        assert!(!warning.contains("AGE-SECRET-KEY"));
        assert!(!workspace.path(".config").exists());

        // What is shown is a key file, for the public key it names.
        workspace.write("shown.txt", &key);
        workspace.write("s.yaml", CLEAR);
        assert_success(&workspace.run(None, &["encrypt", "-i", "--age", shown, "s.yaml"], &[]));
        let output = workspace.run(
            None,
            &["decrypt", "s.yaml"],
            &[("SOPS_AGE_KEY_FILE", "shown.txt")],
        );
        assert_eq!(stdout(&output), CLEAR);
    }
    let output = workspace.run(None, &["keygen", "-q"], &[]);
    assert_success(&output);
    assert_eq!(stderr(&output), "");
}

#[test]
fn cli_keygen_save() {
    let workspace = Workspace::new();

    // The file and its directories are created; standard output is the public key, alone.
    let output = workspace.run(None, &["keygen", "--save"], &[]);
    assert_success(&output);
    let first = stdout(&output).trim_end().to_owned();
    assert!(first.starts_with("age1pq1"), "{first}");
    assert!(stderr(&output).contains(KEYS), "{}", stderr(&output));
    let created = workspace.read(KEYS);
    assert!(created.starts_with(&format!("# public key: {first}\nAGE-SECRET-KEY-PQ-1")));

    // A second key goes at the end, the first one is untouched. `--quiet`: nothing on stderr.
    let output = workspace.run(None, &["keygen", "--save", "--classic", "-q"], &[]);
    assert_success(&output);
    assert_eq!(stderr(&output), "");
    let second = stdout(&output).trim_end().to_owned();
    assert!(!second.starts_with("age1pq1"), "{second}");
    let both = workspace.read(KEYS);
    let added = both.strip_prefix(&created).unwrap();
    assert!(added.starts_with(&format!("\n# public key: {second}\nAGE-SECRET-KEY-1")));

    // Both keys work, and the first one stays the default recipient.
    for key in [&first, &second] {
        workspace.write("s.yaml", CLEAR);
        assert_success(&workspace.run(None, &["encrypt", "-i", "--age", key, "s.yaml"], &[]));
        let output = workspace.run(None, &["decrypt", "s.yaml"], &[]);
        assert_eq!(stdout(&output), CLEAR);
    }
    workspace.write("default.yaml", CLEAR);
    assert_success(&workspace.run(None, &["encrypt", "-q", "-i", "default.yaml"], &[]));
    let output = workspace.run(None, &["recipients", "default.yaml"], &[]);
    assert_eq!(stdout(&output), format!("{first}\n"));
}

/// A file given by name, written by `age-keygen`, its final new line lost.
#[test]
fn cli_keygen_adds_to_a_given_file() {
    let workspace = Workspace::new();
    let existing = std::fs::read_to_string(key_file("age-classic-1")).unwrap();
    let existing = existing.trim_end();
    workspace.write("my-keys.txt", existing);
    assert_success(&workspace.run(None, &["keygen", "my-keys.txt"], &[]));
    let text = workspace.read("my-keys.txt");
    assert!(text.starts_with(&format!("{existing}\n\n# public key: age1pq1")));
    assert!(!workspace.path(KEYS).exists());

    // `--save` with a file: that file too, not the one of the user.
    let output = workspace.run(None, &["keygen", "--save", "my-keys.txt"], &[]);
    assert_success(&output);
    assert!(!stdout(&output).contains("AGE-SECRET-KEY"));
    let both = workspace.read("my-keys.txt");
    assert!(both.starts_with(&text) && both.len() > text.len());
    assert!(!workspace.path(KEYS).exists());

    // The key that was there still opens its files.
    workspace.write("s.yaml", CLEAR);
    let old = recipient("age-classic-1");
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &old, "s.yaml"], &[]));
    let output = workspace.run(
        None,
        &["decrypt", "s.yaml"],
        &[("SOPS_AGE_KEY_FILE", "my-keys.txt")],
    );
    assert_success(&output);
    assert_eq!(stdout(&output), CLEAR);
}

#[test]
fn cli_keygen_refusals() {
    let workspace = Workspace::new();
    workspace.write("config.yaml", CLEAR);
    std::fs::create_dir(workspace.path("directory")).unwrap();
    std::fs::write(workspace.path("bytes"), b"\xff\xfe").unwrap();
    for (file, message) in [
        ("config.yaml", "not an age key file"),
        ("directory", "not a regular file"),
        ("bytes", "UTF-8"),
        ("config.yaml/keys.txt", "config.yaml"),
        ("-", "`-` is not a key file"),
    ] {
        let output = workspace.run(None, &["keygen", file], &[]);
        assert_eq!(output.status.code(), Some(1), "{file}");
        assert!(stderr(&output).contains(message), "{}", stderr(&output));
        assert_eq!(stdout(&output), "", "{file}");
    }
    assert_eq!(workspace.read("config.yaml"), CLEAR);
}

#[cfg(unix)]
#[test]
fn cli_keygen_permissions() {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt as _;

    let workspace = Workspace::new();
    let mode = |name: &str| {
        let metadata = fs::metadata(workspace.path(name)).unwrap();
        metadata.permissions().mode() & 0o777
    };
    let chmod = |name: &str, mode: u32| {
        fs::set_permissions(workspace.path(name), Permissions::from_mode(mode)).unwrap();
    };

    // New file and directories: for their owner only.
    assert_success(&workspace.run(None, &["keygen", "--save"], &[]));
    assert_eq!(mode(KEYS), 0o600);
    assert_eq!(mode(".config/sops/age"), 0o700);

    // Too open, or read-only: corrected, with a warning. Already right: no warning.
    for (before, warned) in [(0o644, true), (0o400, true), (0o600, false)] {
        chmod(KEYS, before);
        let output = workspace.run(None, &["keygen", "--save", "--classic"], &[]);
        assert_success(&output);
        assert_eq!(mode(KEYS), 0o600);
        let warning = format!("permissions changed from {before:04o} to 0600");
        assert_eq!(
            stderr(&output).contains(&warning),
            warned,
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(workspace.read(KEYS).matches("AGE-SECRET-KEY-").count(), 4);

    // A symbolic link (dotfiles) stays a link; a file that is refused keeps its permissions.
    std::os::unix::fs::symlink(workspace.path(KEYS), workspace.path("link.txt")).unwrap();
    assert_success(&workspace.run(None, &["keygen", "--classic", "link.txt"], &[]));
    assert!(
        fs::symlink_metadata(workspace.path("link.txt"))
            .unwrap()
            .is_symlink()
    );
    assert_eq!(workspace.read(KEYS).matches("AGE-SECRET-KEY-").count(), 5);
    workspace.write("config.yaml", CLEAR);
    chmod("config.yaml", 0o644);
    assert!(
        !workspace
            .run(None, &["keygen", "config.yaml"], &[])
            .status
            .success()
    );
    assert_eq!(mode("config.yaml"), 0o644);
}
