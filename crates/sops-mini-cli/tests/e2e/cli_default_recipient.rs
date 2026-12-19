//! New files without `--age`, `--vault-transit` nor `.sops.yaml`: encrypted for the public key of the
//! first age identity (`SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE`, then `sops/age/keys.txt`), with a warning
//! that `--quiet` hides. `updatekeys` never uses this default.

use crate::support::{Workspace, assert_success, key_file, recipient, stderr, stdout};

const CLEAR: &str = "password: s3cret\n";

fn key_text(name: &str) -> String {
    std::fs::read_to_string(key_file(name)).unwrap()
}

#[test]
fn cli_default_recipient() {
    let workspace = Workspace::new();
    workspace.write("secrets.yaml", CLEAR);

    // The first key of `~/.config/sops/age/keys.txt` (HOME is the workspace), with a warning.
    let keys = format!("{}{}", key_text("age-pq-1"), key_text("age-classic-2"));
    workspace.write(".config/sops/age/keys.txt", &keys);
    let output = workspace.run(None, &["encrypt", "-i", "secrets.yaml"], &[]);
    assert_success(&output);
    let warning = stderr(&output);
    assert!(
        warning.starts_with("warning: no recipient given"),
        "{warning}"
    );
    assert!(warning.contains(".config/sops/age/keys.txt"), "{warning}");
    assert!(warning.contains(&recipient("age-pq-1")), "{warning}");
    let listed = workspace.run(None, &["recipients", "secrets.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{}\n", recipient("age-pq-1")));
    let decrypted = workspace.run(None, &["decrypt", "secrets.yaml"], &[]);
    assert_eq!(stdout(&decrypted), CLEAR);

    // `--quiet` / `-q`: same recipient, no warning.
    workspace.write("quiet.yaml", CLEAR);
    let output = workspace.run(None, &["encrypt", "-q", "-i", "quiet.yaml"], &[]);
    assert_success(&output);
    assert_eq!(stderr(&output), "");
    let listed = workspace.run(None, &["recipients", "quiet.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{}\n", recipient("age-pq-1")));

    // `SOPS_AGE_KEY_FILE` comes before `keys.txt`, and the warning names it.
    workspace.write("env.yaml", CLEAR);
    let output = workspace.run(Some("age-classic-1"), &["encrypt", "-i", "env.yaml"], &[]);
    assert_success(&output);
    assert!(
        stderr(&output).contains("age-classic-1.txt"),
        "{}",
        stderr(&output)
    );
    let listed = workspace.run(None, &["recipients", "env.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{}\n", recipient("age-classic-1")));

    // `SOPS_AGE_KEY` comes first.
    workspace.write("inline.yaml", CLEAR);
    let inline = key_text("age-classic-2");
    let output = workspace.run(
        Some("age-classic-1"),
        &["encrypt", "-i", "inline.yaml"],
        &[("SOPS_AGE_KEY", &inline)],
    );
    assert_success(&output);
    assert!(
        stderr(&output).contains("SOPS_AGE_KEY,"),
        "{}",
        stderr(&output)
    );
    let listed = workspace.run(None, &["recipients", "inline.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{}\n", recipient("age-classic-2")));

    // A source without any key is passed over.
    workspace.write(
        "no-keys.txt",
        "# no key yet
",
    );
    workspace.write("skip.yaml", CLEAR);
    let no_keys = workspace.path("no-keys.txt");
    let output = workspace.run(
        None,
        &["encrypt", "-i", "skip.yaml"],
        &[("SOPS_AGE_KEY_FILE", no_keys.to_str().unwrap())],
    );
    assert_success(&output);
    let listed = workspace.run(None, &["recipients", "skip.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{}\n", recipient("age-pq-1")));

    // `updatekeys` does not guess: without `.sops.yaml` nor options, it is an error.
    let before = workspace.read("secrets.yaml");
    let output = workspace.run(None, &["updatekeys", "-y", "secrets.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("no recipient"),
        "{}",
        stderr(&output)
    );
    assert_eq!(workspace.read("secrets.yaml"), before);

    // A `.sops.yaml` wins over the default, without a warning.
    let age2 = recipient("age-classic-2");
    workspace.write(".sops.yaml", &format!("creation_rules:\n  - age: {age2}\n"));
    workspace.write("rule.yaml", CLEAR);
    let output = workspace.run(None, &["encrypt", "-i", "rule.yaml"], &[]);
    assert_success(&output);
    assert_eq!(stderr(&output), "");
    let listed = workspace.run(None, &["recipients", "rule.yaml"], &[]);
    assert_eq!(stdout(&listed), format!("{age2}\n"));
}
