//! Options and their checks: `--config`, input and output types, Vault recipients
//! listing, files that cannot be read.

use std::path::Path;

use crate::support::{Workspace, assert_success, recipient, stderr, stdout};

#[test]
fn cli_options() {
    let workspace = Workspace::new();
    let age = recipient("age-classic-1");

    // Options that do not apply to a command.
    for arguments in [
        &["decrypt", "--age", "age1x", "a.yaml"][..],
        &["recipients", "-i", "a.yaml"],
        &["encrypt", "-y", "a.yaml"],
        &["encrypt"],
    ] {
        let output = workspace.run(None, arguments, &[]);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }

    // Standard input needs a type; formats are not converted.
    let output = workspace.run(None, &["decrypt", "-"], &[]);
    assert!(stderr(&output).contains("--input-type is needed"));
    workspace.write("secrets.yaml", "password: s3cret\n");
    let output = workspace.run(
        None,
        &[
            "encrypt",
            "--age",
            &age,
            "--output-type",
            "toml",
            "secrets.yaml",
        ],
        &[],
    );
    assert!(stderr(&output).contains("converting between formats is not supported"));
    let output = workspace.run(
        None,
        &[
            "encrypt",
            "--age",
            &age,
            "--output-type",
            "yaml",
            "secrets.yaml",
        ],
        &[],
    );
    assert_success(&output);

    // `-i` with standard input writes to standard output.
    let output = workspace.run_with_input(
        None,
        &["encrypt", "-i", "--input-type", "yaml", "--age", &age, "-"],
        &[],
        "a: 1\n",
    );
    assert_success(&output);
    assert!(stdout(&output).contains("a: ENC[AES256_GCM,"));

    // A file that does not exist.
    let output = workspace.run(Some("age-classic-1"), &["decrypt", "missing.yaml"], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("missing.yaml"));

    // `--config` gives the creation rules; a missing or invalid file is an error.
    workspace.write(
        "conf/rules.yaml",
        &format!("creation_rules:\n  - age: {age}\n"),
    );
    assert_success(&workspace.run(
        None,
        &[
            "encrypt",
            "-i",
            "--config",
            "conf/rules.yaml",
            "secrets.yaml",
        ],
        &[],
    ));
    assert_eq!(
        stdout(&workspace.run(None, &["recipients", "secrets.yaml"], &[])),
        format!("{age}\n")
    );
    workspace.write("other.yaml", "a: 1\n");
    let output = workspace.run(
        None,
        &["encrypt", "--config", "nope.yaml", "other.yaml"],
        &[],
    );
    assert!(stderr(&output).contains("nope.yaml"));
    workspace.write("conf/bad.yaml", "creation_rules: [\n");
    let output = workspace.run(
        None,
        &["encrypt", "--config", "conf/bad.yaml", "other.yaml"],
        &[],
    );
    assert!(stderr(&output).contains("not valid YAML"));

    // Vault recipients are listed as `<address>/v1/<engine>/keys/<name>`, read from a sops file.
    let reference = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../sops-mini/tests/sops_reference/encrypted/17-vault.enc.yaml");
    let output = workspace.run(None, &["recipients", reference.to_str().unwrap()], &[]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        "http://127.0.0.1:8299/v1/transit/keys/sops\n"
    );
}
