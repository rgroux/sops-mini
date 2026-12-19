//! Any modification of an encrypted file is detected: values, IVs, tags, the MAC, `lastmodified`, the
//! wrapped data key, removed or swapped values.

use sops_mini::{Error, Format, decrypt};

use crate::support::{encrypted, identities};

/// Replaces the first occurrence of `field:<text>` at or after `anchor`, flipping one base64 character.
fn flip_in_field(document: &str, anchor: &str, field: &str) -> String {
    let start = document.find(anchor).unwrap();
    let field_start = start + document[start..].find(field).unwrap() + field.len();
    let mut bytes = document.as_bytes().to_vec();
    bytes[field_start] = if bytes[field_start] == b'A' {
        b'B'
    } else {
        b'A'
    };
    String::from_utf8(bytes).unwrap()
}

/// Swaps the encrypted values of two keys of 01-flat.
fn swap_values(document: &str) -> String {
    let lines: Vec<&str> = document.lines().collect();
    let user = lines
        .iter()
        .position(|line| line.starts_with("user: "))
        .unwrap();
    let password = lines
        .iter()
        .position(|line| line.starts_with("password: "))
        .unwrap();
    let mut swapped: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
    swapped[user] = format!("user: {}", &lines[password]["password: ".len()..]);
    swapped[password] = format!("password: {}", &lines[user]["user: ".len()..]);
    swapped.join("\n") + "\n"
}

#[test]
fn decrypt_detects_tampering() {
    let original = encrypted("01-flat");
    let key = identities("age-classic-1");
    let removed_line = original
        .lines()
        .filter(|line| !line.starts_with("url: "))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let lastmodified = original.replacen("lastmodified: \"20", "lastmodified: \"19", 1);

    for (name, tampered) in [
        (
            "value data",
            flip_in_field(&original, "greeting: ", "data:"),
        ),
        ("value IV", flip_in_field(&original, "greeting: ", "iv:")),
        ("value tag", flip_in_field(&original, "greeting: ", "tag:")),
        ("MAC", flip_in_field(&original, "mac: ", "data:")),
        ("lastmodified", lastmodified),
        ("removed value", removed_line),
        ("swapped values", swap_values(&original)),
    ] {
        let result = decrypt(&tampered, Format::Yaml, &key);
        assert!(
            matches!(result, Err(Error::MacMismatch | Error::Corrupted { .. })),
            "{name}: {result:?}"
        );
    }

    // The wrapped data key is authenticated by age: a modified `enc` opens nothing.
    let enc_line = original
        .lines()
        .find(|line| line.trim_start().starts_with("YWdl"))
        .unwrap();
    let damaged = original.replacen(enc_line, &enc_line.replacen("YWdl", "YWdm", 1), 1);
    assert!(decrypt(&damaged, Format::Yaml, &key).is_err());
}
