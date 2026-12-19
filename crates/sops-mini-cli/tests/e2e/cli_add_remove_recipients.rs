//! `updatekeys --add-age` / `--rm-age` (and the Vault Transit forms) edit the recipients of the file.
//! Adding keeps the data key; removing gives the file a new data key. Mistakes are errors.

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

const CLEAR: &str = "password: s3cret\ntoken: t0ken\n";

/// The encrypted values: the file without its `sops` section.
fn values(document: &str) -> String {
    document[..document.find("\nsops:\n").unwrap()].to_owned()
}

fn listed(workspace: &Workspace, file: &str) -> String {
    stdout(&workspace.run(None, &["recipients", file], &[]))
}

#[test]
fn cli_add_remove_recipients() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    workspace.write("s.yaml", CLEAR);
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &first, "s.yaml"], &[]));
    let encrypted = workspace.read("s.yaml");

    // Adding: same data key, same encrypted values.
    let output = workspace.run(
        Some("age-classic-1"),
        &["updatekeys", "-y", "--add-age", &second, "s.yaml"],
        &[],
    );
    assert_success(&output);
    assert!(stderr(&output).contains(&format!("+ {second}")));
    assert!(
        !stderr(&output).contains("new data key"),
        "{}",
        stderr(&output)
    );
    let shared = workspace.read("s.yaml");
    assert_eq!(values(&shared), values(&encrypted));
    assert_eq!(listed(&workspace, "s.yaml"), format!("{first}\n{second}\n"));

    // Answering no changes nothing.
    let output = workspace.run_with_input(
        Some("age-classic-1"),
        &["updatekeys", "--rm-age", &first, "s.yaml"],
        &[],
        "n\n",
    );
    assert_success(&output);
    assert_eq!(workspace.read("s.yaml"), shared);

    // Removing: new data key, every value encrypted again; the removed key opens nothing.
    let output = workspace.run(
        Some("age-classic-2"),
        &["updatekeys", "-y", "--rm-age", &first, "s.yaml"],
        &[],
    );
    assert_success(&output);
    assert!(stderr(&output).contains(&format!("- {first}")));
    assert!(
        stderr(&output).contains("new data key"),
        "{}",
        stderr(&output)
    );
    let rotated = workspace.read("s.yaml");
    assert_ne!(values(&rotated), values(&shared));
    assert_eq!(listed(&workspace, "s.yaml"), format!("{second}\n"));
    let refused = workspace.run(Some("age-classic-1"), &["decrypt", "s.yaml"], &[]);
    assert_eq!(refused.status.code(), Some(1));
    let decrypted = workspace.run(Some("age-classic-2"), &["decrypt", "s.yaml"], &[]);
    assert_eq!(stdout(&decrypted), CLEAR);

    // Both at once, repeatable and comma-separated.
    let pq = recipient("age-pq-1");
    let output = workspace.run(
        Some("age-classic-2"),
        &[
            "updatekeys",
            "-y",
            "--allow-mixed-pq",
            "--add-age",
            &format!("{first},{pq}"),
            "--rm-age",
            &second,
            "s.yaml",
        ],
        &[],
    );
    assert_success(&output);
    assert_eq!(listed(&workspace, "s.yaml"), format!("{first}\n{pq}\n"));
}

#[test]
fn cli_add_remove_recipients_errors() {
    let workspace = Workspace::new();
    let (first, second) = (recipient("age-classic-1"), recipient("age-classic-2"));
    workspace.write("s.yaml", CLEAR);
    assert_success(&workspace.run(None, &["encrypt", "-i", "--age", &first, "s.yaml"], &[]));
    let before = workspace.read("s.yaml");
    let vault = "https://openbao.example.org:8200/v1/transit/keys/sops";

    for (arguments, message) in [
        (vec!["--rm-age", second.as_str()], "is not a recipient"),
        (vec!["--rm-vault-transit", vault], "is not a recipient"),
        (vec!["--add-age", first.as_str()], "is already a recipient"),
        (
            vec!["--rm-age", first.as_str()],
            "cannot remove the last recipient",
        ),
        (
            vec!["--add-age", second.as_str(), "--rm-age", second.as_str()],
            "is both added and removed",
        ),
        (vec!["--add-age", &recipient("age-pq-1")], "post-quantum"),
    ] {
        let mut command = vec!["updatekeys", "-y"];
        command.extend(arguments);
        command.push("s.yaml");
        let output = workspace.run(Some("age-classic-1"), &command, &[]);
        assert_eq!(output.status.code(), Some(1), "{command:?}");
        assert!(
            stderr(&output).contains(message),
            "{command:?}: {}",
            stderr(&output)
        );
        assert_eq!(workspace.read("s.yaml"), before, "{command:?}");
    }

    // With --age, --vault-transit or --config, or another command: invalid arguments.
    for command in [
        vec![
            "updatekeys",
            "--add-age",
            second.as_str(),
            "--age",
            first.as_str(),
            "s.yaml",
        ],
        vec![
            "updatekeys",
            "--rm-age",
            first.as_str(),
            "--config",
            ".sops.yaml",
            "s.yaml",
        ],
        vec!["encrypt", "--add-age", second.as_str(), "s.yaml"],
    ] {
        let output = workspace.run(None, &command, &[]);
        assert_eq!(output.status.code(), Some(2), "{command:?}");
    }
}
