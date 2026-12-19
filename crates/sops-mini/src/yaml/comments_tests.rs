//! Unit tests of `comments.rs`: comments encrypted as sops does, and the damaged ones. Whole files
//! written by sops are covered by the end-to-end tests.

use crate::format::value_type::ValueType;
use crate::test_support::{decrypt_text, encrypt_text, identity, recipient, seal_with_key_of};
use crate::yaml::backend::Yaml;
use crate::{Error, Identities, Recipients};

fn key() -> Identities {
    Identities::new().with_age(identity("age-classic-1"))
}

/// An encrypted file with a list and a plain value.
fn encrypted() -> String {
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    encrypt_text::<Yaml>("list:\n  - a\nkey: v\n", &recipients).unwrap()
}

/// `ENC[…]` sealed with the data key of `file`.
fn seal(file: &str, plaintext: &[u8], additional_data: &str, value_type: ValueType) -> String {
    seal_with_key_of::<Yaml>(file, &key(), plaintext, additional_data, value_type)
}

/// The reason of a `Corrupted` error.
fn corrupted_reason(result: Result<String, Error>) -> String {
    match result {
        Err(Error::Corrupted { reason, .. }) => reason,
        other => panic!("not a corrupted file: {other:?}"),
    }
}

#[test]
fn comment_lines_and_list_items_are_decrypted() {
    let file = encrypted();
    let line = seal(&file, b" top comment", "", ValueType::Comment);
    let item = seal(&file, b" in the list", "list:", ValueType::Comment);
    let file = format!(
        "#{line}\n{}",
        file.replacen("  - ENC[", &format!("  - {item}\n  - ENC["), 1)
    );
    let clear = decrypt_text::<Yaml>(&file, &key()).unwrap();
    assert!(
        clear.starts_with("# top comment\nlist:\n  # in the list\n  - a\n"),
        "{clear}"
    );
}

#[test]
fn damaged_comment_lines_are_refused() {
    let file = encrypted();
    for (plaintext, additional_data, value_type, expected) in [
        (&b" x"[..], "", ValueType::Str, "without the comment type"),
        (
            b" x",
            "elsewhere:",
            ValueType::Comment,
            "authentication failed",
        ),
        (b"\xff", "", ValueType::Comment, "not UTF-8"),
    ] {
        let line = seal(&file, plaintext, additional_data, value_type);
        let reason = corrupted_reason(decrypt_text::<Yaml>(&format!("#{line}\n{file}"), &key()));
        assert!(reason.contains(expected), "{reason}");
    }
}

#[test]
fn a_comment_as_a_mapping_value_is_refused() {
    let file = encrypted();
    let start = file.find("key: ").unwrap() + "key: ".len();
    let end = start + file[start..].find('\n').unwrap();
    let comment = seal(&file, b" x", "key:", ValueType::Comment);
    let file = format!("{}{comment}{}", &file[..start], &file[end..]);
    let reason = corrupted_reason(decrypt_text::<Yaml>(&file, &key()));
    assert!(reason.contains("outside a list item"), "{reason}");
}
