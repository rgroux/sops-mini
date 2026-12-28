//! Reading a file that someone else may have written or modified.

use std::collections::HashSet;
use std::path::Path;
use std::sync::LazyLock;
use std::{fs, str};

use sops_mini::{Format, decrypt, decrypt_binary, recipients};

use crate::keys::identities;
use crate::tree::Node;

const TEXT_FORMATS: [Format; 3] = [Format::Yaml, Format::Json, Format::Toml];

/// The encrypted files the fuzzer starts from (`cargo xtask fuzz` gives it the same directories).
const GENUINE: [&str; 2] = [
    "../../crates/sops-mini/tests/sops_reference/encrypted",
    "seeds/decrypt",
];

/// The authenticated content of every genuine file.
static KNOWN_CONTENTS: LazyLock<HashSet<Vec<u8>>> = LazyLock::new(|| {
    let mut contents = HashSet::new();
    for directory in GENUINE {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        for entry in fs::read_dir(directory).expect("the directory of the seeds") {
            let path = entry.expect("an entry of the seeds").path();
            if let Ok(input) = fs::read_to_string(path) {
                contents.extend(authenticated_contents(&input));
            }
        }
    }
    assert!(!contents.is_empty(), "no genuine file");
    contents
});

/// Takes the input as an encrypted file, in every format:
/// - reading it never panics;
/// - when it opens, it holds the values of a genuine file. The fuzzer has no way to compute a MAC:
///   other values would mean that a modification went unnoticed.
pub fn check(input: &[u8]) {
    let Ok(input) = str::from_utf8(input) else {
        return;
    };
    for format in [Format::Yaml, Format::Json, Format::Toml, Format::Binary] {
        let _ = recipients(input, format);
    }
    let contents = authenticated_contents(input);
    // With this option of sops, the clear values of a file are not authenticated.
    if input.contains("mac_only_encrypted") {
        return;
    }
    for content in contents {
        assert!(
            KNOWN_CONTENTS.contains(&content),
            "a modified file was accepted, with the values {:?}",
            String::from_utf8_lossy(&content)
        );
    }
}

/// What the MAC of the file covers, for each format that opens it: the text of every value, end to end.
fn authenticated_contents(input: &str) -> Vec<Vec<u8>> {
    let identities = identities();
    let mut contents = Vec::new();
    for format in TEXT_FORMATS {
        if let Ok(clear) = decrypt(input, format, &identities) {
            let document = Node::parse(&clear, format)
                .unwrap_or_else(|| panic!("the decrypted text is not {format}:\n{clear}"));
            let document = if format == Format::Yaml {
                document.scalars_of_sops()
            } else {
                document
            };
            let mut content = Vec::new();
            document.walk(&mut Vec::new(), &mut |_, scalar| {
                content.extend_from_slice(scalar.text.as_bytes());
            });
            contents.push(content);
        }
    }
    contents.extend(decrypt_binary(input, &identities));
    contents
}
