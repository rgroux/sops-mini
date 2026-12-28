//! Helpers shared by the end-to-end tests: test keys, reference files, semantic comparison.

use std::fs;
use std::path::PathBuf;

use sops_mini::Identities;

/// Names of the encrypted reference files that age keys open (without `.enc.yaml`), in order.
pub(crate) const CASES: [&str; 23] = [
    "01-flat",
    "02-nested",
    "03-lists",
    "04-types",
    "05-empty",
    "06-unicode",
    "07-multiline",
    "08-comments",
    "09-unencrypted-suffix",
    "10-flow-style",
    "11-two-recipients",
    "12-edited-twice",
    "13-pq",
    "14-two-pq",
    "15-mixed",
    "16-rotated-add",
    // Has an age entry too; 17-vault is covered by the Vault tests.
    "18-age-and-vault",
    "19-rules",
    "20-encrypted-regex",
    "21-unencrypted-regex",
    "22-encrypted-regex-subtree",
    "23-mac-only-encrypted",
    "24-dates",
];

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// Content of a reference file, for example `encrypted/01-flat.enc.yaml`.
pub(crate) fn reference(relative: &str) -> String {
    fs::read_to_string(tests_dir().join("sops_reference").join(relative)).unwrap()
}

/// Bytes of a reference file, for binary contents.
#[cfg(feature = "json")]
pub(crate) fn reference_bytes(relative: &str) -> Vec<u8> {
    fs::read(tests_dir().join("sops_reference").join(relative)).unwrap()
}

/// Encrypted reference file of a case.
pub(crate) fn encrypted(case: &str) -> String {
    reference(&format!("encrypted/{case}.enc.yaml"))
}

/// Secret key of a test key file, for example `age-classic-1`.
pub(crate) fn identity(name: &str) -> String {
    key_file(name)
        .lines()
        .find(|line| line.starts_with("AGE-SECRET-KEY"))
        .unwrap()
        .to_owned()
}

/// Public key of a test key file.
pub(crate) fn recipient(name: &str) -> String {
    key_file(name)
        .lines()
        .find_map(|line| line.strip_prefix("# public key: "))
        .unwrap()
        .to_owned()
}

fn key_file(name: &str) -> String {
    fs::read_to_string(tests_dir().join("keys").join(format!("{name}.txt"))).unwrap()
}

/// Identities holding one test key.
pub(crate) fn identities(name: &str) -> Identities {
    Identities::new().with_age(identity(name))
}

/// The key that opens every case (the first recipient used by the generation script).
pub(crate) fn key_of(case: &str) -> &'static str {
    match case {
        "13-pq" | "14-two-pq" => "age-pq-1",
        _ => "age-classic-1",
    }
}

/// Asserts that two YAML documents hold the same values and the same comments.
///
/// Numbers are compared by value: `sops decrypt` prints the float `1.0` as `1` (which reads back as an
/// integer), whereas sops-mini writes `1.0` and keeps the type.
pub(crate) fn assert_same_document(found: &str, expected: &str, context: &str) {
    let found_value = numbers_as_floats(yaml_serde::from_str(found).unwrap());
    let expected_value = numbers_as_floats(yaml_serde::from_str(expected).unwrap());
    assert_eq!(
        found_value, expected_value,
        "{context}: values differ\n{found}"
    );
    assert_eq!(
        comments(found),
        comments(expected),
        "{context}: comments differ\n{found}"
    );
}

fn numbers_as_floats(value: yaml_serde::Value) -> yaml_serde::Value {
    use yaml_serde::Value;
    match value {
        Value::Number(number) => Value::from(number.as_f64().unwrap()),
        Value::Sequence(items) => {
            Value::Sequence(items.into_iter().map(numbers_as_floats).collect())
        }
        Value::Mapping(mapping) => Value::Mapping(
            mapping
                .into_iter()
                .map(|(key, child)| (key, numbers_as_floats(child)))
                .collect(),
        ),
        other => other,
    }
}

/// Comment texts of a document, in order. Trailing comments count too: sops moves them onto their own
/// line when it decrypts, sops-mini leaves them where they are.
fn comments(document: &str) -> Vec<String> {
    document
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                Some(trimmed)
            } else {
                line.find(" #").map(|start| &line[start + 1..])
            }
        })
        .map(str::to_owned)
        .collect()
}

/// The `sops` binary of the interoperability tests: `SOPS_BIN`, else `sops` found on `PATH`.
pub(crate) fn sops_bin() -> std::path::PathBuf {
    let name = if cfg!(windows) { "sops.exe" } else { "sops" };
    std::env::var_os("SOPS_BIN")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|directory| directory.join(name))
                .find(|candidate| candidate.is_file())
        })
        .expect("no sops binary: put sops on PATH or set SOPS_BIN")
}

/// Path of a test key file, for the `sops` binary (`SOPS_AGE_KEY_FILE`).
pub(crate) fn key_path(name: &str) -> PathBuf {
    tests_dir().join("keys").join(format!("{name}.txt"))
}

/// Runs `sops` with one test key file and returns its standard output; a failure stops the test.
pub(crate) fn run_sops(sops: &std::path::Path, key: &str, arguments: &[&str]) -> String {
    let output = std::process::Command::new(sops)
        .args(arguments)
        .env("SOPS_AGE_KEY_FILE", key_path(key))
        .env_remove("SOPS_AGE_KEY")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "sops {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
