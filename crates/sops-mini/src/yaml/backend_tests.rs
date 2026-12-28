//! Unit tests of the YAML backend. Whole files are covered by the end-to-end tests.

use super::{Yaml, data_scalars};
use crate::format::value_type::ValueType;
use crate::test_support::{
    decrypt_text, encrypt_text, identity, recipient, reencrypt_text, reference, seal_with_key_of,
};
use crate::yaml::scanner::scan;
use crate::{Error, Identities, Recipients};

fn classic_1() -> Recipients {
    Recipients::new().with_age(recipient("age-classic-1"))
}

fn key() -> Identities {
    Identities::new().with_age(identity("age-classic-1"))
}

fn encrypt_yaml(clear: &str) -> Result<String, Error> {
    encrypt_text::<Yaml>(clear, &classic_1())
}

fn decrypt_yaml(source: &str) -> Result<String, Error> {
    decrypt_text::<Yaml>(source, &key())
}

// Encryption.

#[test]
fn values_are_encrypted_comments_and_layout_kept() {
    let clear = "# header\na: 1 # trailing\nb:\n  c: text\n  empty: \"\"\n  nothing:\npublic_unencrypted: clear\n";
    let encrypted = encrypt_yaml(clear).unwrap();
    let lines: Vec<&str> = encrypted.lines().collect();
    assert_eq!(lines[0], "# header");
    assert!(
        lines[1].starts_with("a: ENC[AES256_GCM,") && lines[1].ends_with(",type:int] # trailing")
    );
    assert_eq!(lines[2], "b:");
    assert!(lines[3].starts_with("  c: ENC[AES256_GCM,") && lines[3].ends_with(",type:str]"));
    assert_eq!(lines[4], "  empty: \"\"");
    assert_eq!(lines[5], "  nothing:");
    assert_eq!(lines[6], "public_unencrypted: clear");
    assert_eq!(lines[7], "sops:");
    assert_eq!(decrypt_yaml(&encrypted).unwrap(), clear);
}

#[test]
fn comment_on_a_block_header_is_kept() {
    let encrypted = encrypt_yaml("key: | # about the key\n  line 1\n  line 2\nnext: 1\n").unwrap();
    assert!(
        encrypted
            .lines()
            .next()
            .unwrap()
            .ends_with(",type:str] # about the key")
    );
    assert_eq!(
        decrypt_yaml(&encrypted).unwrap(),
        "key: \"line 1\\nline 2\\n\" # about the key\nnext: 1\n"
    );
}

#[test]
fn reencrypt_keeps_the_layout() {
    let encrypted = encrypt_yaml("# note\na: 1\n").unwrap();
    let edited = reencrypt_text::<Yaml>(&encrypted, "# note\na: 2\n", &key()).unwrap();
    assert_eq!(decrypt_yaml(&edited).unwrap(), "# note\na: 2\n");
}

#[test]
fn already_encrypted_document_is_refused() {
    let encrypted = encrypt_yaml("a: 1\n").unwrap();
    assert_eq!(encrypt_yaml(&encrypted), Err(Error::AlreadyEncrypted));
}

// Decryption.

#[test]
fn metadata_values_are_not_data() {
    let document = scan("a: 1\nsops:\n    version: 3.13.3\n").unwrap();
    assert_eq!(data_scalars(&document).count(), 1);
}

#[test]
fn clear_value_on_an_encrypted_path_is_refused() {
    let source = reference("encrypted/01-flat.enc.yaml").replacen(
        "greeting: ENC[",
        "greeting: hello\nx: ENC[",
        1,
    );
    assert_eq!(
        decrypt_yaml(&source).err(),
        Some(Error::Corrupted {
            path: "greeting".to_owned(),
            reason: "value is not encrypted".to_owned()
        })
    );
}

#[test]
fn value_moved_to_another_key_fails_authentication() {
    let source = reference("encrypted/01-flat.enc.yaml").replacen("user: ", "renamed: ", 1);
    assert_eq!(
        decrypt_yaml(&source).err(),
        Some(Error::Corrupted {
            path: "renamed".to_owned(),
            reason: "authentication failed".to_owned()
        })
    );
}

#[test]
fn error_never_quotes_a_value_that_looks_encrypted() {
    let source = reference("encrypted/01-flat.enc.yaml").replacen(
        "greeting: ENC[AES256_GCM,",
        "greeting: ENC[my secret,",
        1,
    );
    let error = decrypt_yaml(&source).unwrap_err();
    assert!(!error.to_string().contains("secret"), "{error}");
}

#[test]
fn clear_comments_are_kept_as_they_are() {
    let source = reference("encrypted/01-flat.enc.yaml").replacen(
        "greeting:",
        "# added by hand\ngreeting:",
        1,
    );
    let clear = decrypt_yaml(&source).unwrap();
    assert!(clear.contains("# added by hand\ngreeting: hello\n"));
}

// Empty document.

#[test]
fn empty_document_is_the_sops_section_alone() {
    for (clear, decrypted) in [
        ("{}\n", "{}\n"),
        ("{ }", "{}\n"),
        ("# about\n{} # nothing yet\n", "# about\n{}\n"),
    ] {
        let encrypted = encrypt_yaml(clear).unwrap();
        let before_sops = &encrypted[..encrypted.find("sops:").unwrap()];
        assert!(!before_sops.contains("{}"), "{clear:?}: {encrypted}");
        assert_eq!(decrypt_yaml(&encrypted).unwrap(), decrypted, "{clear:?}");
    }

    // Filled, then emptied again: the data key is kept and the file stays valid.
    let empty = encrypt_yaml("{}\n").unwrap();
    let filled = reencrypt_text::<Yaml>(&empty, "a: 1\n", &key()).unwrap();
    assert_eq!(decrypt_yaml(&filled).unwrap(), "a: 1\n");
    let emptied = reencrypt_text::<Yaml>(&filled, "{}\n", &key()).unwrap();
    assert!(emptied.starts_with("sops:"), "{emptied}");
    assert_eq!(decrypt_yaml(&emptied).unwrap(), "{}\n");
}

#[test]
fn a_document_without_final_new_line_gets_one() {
    let file = encrypt_yaml("a: 1").unwrap();
    assert!(file.contains("\nsops:\n"), "{file}");
    assert_eq!(decrypt_yaml(&file).unwrap(), "a: 1\n");
}

/// Written by some Windows editors.
#[test]
fn a_byte_order_mark_is_dropped() {
    let file = encrypt_yaml("\u{feff}a: 1\nb:\n  c: x\n").unwrap();
    assert!(file.starts_with("a: ENC["), "{file}");
    assert_eq!(decrypt_yaml(&file).unwrap(), "a: 1\nb:\n  c: x\n");
}

/// It would be taken for an encrypted comment, and the file could not be opened.
#[test]
fn a_clear_comment_that_looks_encrypted_is_refused() {
    let error = encrypt_yaml("a: 1\n#ENC[old]\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "unsupported by sops-mini: comment starting with `ENC[` (line 2)"
    );
    assert!(encrypt_yaml("a: 1 # ENC[old]\n").is_ok());
}

/// The end of line added before the `sops` section must not become a part of the last value.
#[test]
fn a_clear_block_without_final_new_line_keeps_its_value() {
    for (clear, decrypted) in [
        (
            "a_unencrypted: | # note\n  one\n  two",
            "a_unencrypted: \"one\\ntwo\" # note\n",
        ),
        ("a_unencrypted: |\n  one", "a_unencrypted: one\n"),
        ("a: |+\n  ", "a: ''\n"),
    ] {
        let file = encrypt_yaml(clear).unwrap();
        assert_eq!(decrypt_yaml(&file).unwrap(), decrypted, "{clear:?}");
    }
}

/// Decrypted, the value is written with escape sequences: a raw U+2028 would end its line.
#[test]
fn unicode_line_breaks_in_a_value_are_kept() {
    let clear = "a: \"x\\u2028y\\nz\\u0085\"\n";
    let raw = "a: \"x\u{2028}y\\nz\\u0085\"\n";
    for source in [clear, raw] {
        let decrypted = decrypt_yaml(&encrypt_yaml(source).unwrap()).unwrap();
        assert_eq!(decrypted, clear);
    }
}

/// Octal numbers and underscores, as sops reads them; a string that looks like one keeps its quotes.
#[test]
fn numbers_are_those_of_sops() {
    let clear = "mode: 0644\nsize: 1_000\nzip: 0864\ntext: \"0644\"\nother: '1_000'\n";
    let file = encrypt_yaml(clear).unwrap();
    assert_eq!(file.matches("type:int").count(), 2, "{file}");
    assert_eq!(
        decrypt_yaml(&file).unwrap(),
        "mode: 420\nsize: 1000\nzip: 864.0\ntext: '0644'\nother: \"1_000\"\n"
    );
    // Left clear, they stay as written.
    let clear = "mode_unencrypted: 0644\n";
    assert_eq!(decrypt_yaml(&encrypt_yaml(clear).unwrap()).unwrap(), clear);
}

/// Written by sops-mini 0.2.6: the text `0644` is in the MAC, and the key is not a string.
#[test]
fn a_file_of_an_earlier_version_still_opens() {
    const FILE: &str = include_str!("../../tests/sops_mini_0_2_6/clear-number-and-key.enc.yaml");
    let clear = "mode_unencrypted: 0644\n8080: x\n";
    assert_eq!(decrypt_yaml(FILE).unwrap(), clear);
    // A modification is still refused.
    let modified = FILE.replace("mode_unencrypted: 0644", "mode_unencrypted: 0645");
    assert_eq!(decrypt_yaml(&modified).unwrap_err(), Error::MacMismatch);
}

/// Also from 0.2.6: the dates are strings.
#[test]
fn dates_of_an_earlier_version_still_open() {
    const FILE: &str = include_str!("../../tests/sops_mini_0_2_6/dates.enc.yaml");
    let clear = "day_unencrypted: 2020-01-02\nmode_unencrypted: 0644\nday: \"2020-01-02\"\n";
    assert_eq!(decrypt_yaml(FILE).unwrap(), clear);
    let modified = FILE.replace("day_unencrypted: 2020-01-02", "day_unencrypted: 2020-01-03");
    assert_eq!(decrypt_yaml(&modified).unwrap_err(), Error::MacMismatch);
}

#[test]
fn dates_are_those_of_sops() {
    let clear = "day: 2020-1-2\ntext: \"2020-01-02\"\nnone: 2021-02-29\n";
    let file = encrypt_yaml(clear).unwrap();
    assert_eq!(file.matches("type:time]").count(), 1, "{file}");
    assert_eq!(
        decrypt_yaml(&file).unwrap(),
        "day: 2020-01-02T00:00:00Z\ntext: \"2020-01-02\"\nnone: 2021-02-29\n"
    );
    // Left in clear: kept as written.
    let clear = "day_unencrypted: 2020-1-2\n";
    assert_eq!(decrypt_yaml(&encrypt_yaml(clear).unwrap()).unwrap(), clear);
}

/// It would be written without quotes.
#[test]
fn a_time_that_is_not_a_date_is_refused() {
    let file = encrypt_yaml("day: 2020-01-02\n").unwrap();
    for text in ["x\nadded: 1", "2020-1-2"] {
        let sealed =
            seal_with_key_of::<Yaml>(&file, &key(), text.as_bytes(), "day:", ValueType::Time);
        let line = file.lines().next().unwrap();
        let error = decrypt_yaml(&file.replacen(line, &format!("day: {sealed}"), 1)).unwrap_err();
        assert_eq!(
            error,
            Error::Corrupted {
                path: "day".to_owned(),
                reason: "decrypted text is not a date".to_owned()
            }
        );
    }
}

#[test]
fn a_key_that_is_not_a_string_is_refused() {
    for key in ["8080", "true", "~", "1.5", "010", "1_000", "2020-01-02"] {
        assert_eq!(
            encrypt_yaml(&format!("a:\n  - {key}: x\n"))
                .unwrap_err()
                .to_string(),
            "unsupported by sops-mini: key that is not a string, which sops refuses: write it \
             between quotes (line 2)",
            "{key}"
        );
    }
    assert!(encrypt_yaml("\"8080\": x\non: y\n1:30: z\n").is_ok());
}
