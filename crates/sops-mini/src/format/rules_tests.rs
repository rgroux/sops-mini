//! Unit tests of `rules.rs`: the decisions of sops for each rule.

use super::{DEFAULT_UNENCRYPTED_SUFFIX, EncryptionRules, KeyRegex};
use crate::{Error, Options};

fn path(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

fn regex(pattern: &str) -> KeyRegex {
    KeyRegex::new(pattern, "test").unwrap()
}

#[test]
fn unencrypted_suffix_covers_the_subtree() {
    let rules = EncryptionRules::new_file();
    assert!(rules.is_encrypted(&path(&["secret"])));
    assert!(!rules.is_encrypted(&path(&["public_unencrypted"])));
    assert!(!rules.is_encrypted(&path(&["tree_unencrypted", "inner"])));
    let empty = EncryptionRules {
        unencrypted_suffix: Some(String::new()),
        ..EncryptionRules::none()
    };
    assert!(empty.is_encrypted(&path(&["public_unencrypted"])));
}

#[test]
fn without_rule_field_values_read_like_the_default_suffix() {
    let rules = EncryptionRules::none();
    assert!(rules.is_encrypted(&path(&["data"])));
    assert!(!rules.is_encrypted(&path(&[&format!("a{DEFAULT_UNENCRYPTED_SUFFIX}")])));
}

#[test]
fn encrypted_regex_encrypts_only_matching_paths() {
    let rules = EncryptionRules {
        encrypted_regex: Some(regex("^(password|token)$")),
        ..EncryptionRules::none()
    };
    assert!(rules.is_encrypted(&path(&["db", "password"])));
    assert!(rules.is_encrypted(&path(&["api", "token"])));
    assert!(!rules.is_encrypted(&path(&["db", "host"])));
    // Not anchored: searched anywhere in each key, and a matching parent covers its subtree.
    let loose = EncryptionRules {
        encrypted_regex: Some(regex("db")),
        ..EncryptionRules::none()
    };
    assert!(loose.is_encrypted(&path(&["mydb_settings", "port"])));
    // The `_unencrypted` suffix has no effect under another rule.
    assert!(rules.is_encrypted(&path(&["password_unencrypted", "password"])));
}

#[test]
fn unencrypted_regex_leaves_matching_paths_clear() {
    let rules = EncryptionRules {
        unencrypted_regex: Some(regex("^(host|port)$")),
        ..EncryptionRules::none()
    };
    assert!(!rules.is_encrypted(&path(&["db", "host"])));
    assert!(!rules.is_encrypted(&path(&["host", "password"])));
    assert!(rules.is_encrypted(&path(&["db", "password"])));
}

#[test]
fn new_file_rules_come_from_the_options() {
    assert_eq!(
        EncryptionRules::for_new_file(&Options::new()).unwrap(),
        EncryptionRules::new_file()
    );
    let rules = EncryptionRules::for_new_file(&Options::new().with_encrypted_regex("^a$")).unwrap();
    assert_eq!(rules.unencrypted_suffix, None);
    assert_eq!(rules.encrypted_regex.unwrap().pattern(), "^a$");
    // The last rule given wins.
    let options = Options::new()
        .with_encrypted_regex("^a$")
        .with_unencrypted_regex("^b$");
    let rules = EncryptionRules::for_new_file(&options).unwrap();
    assert_eq!(
        (rules.encrypted_regex, rules.unencrypted_regex),
        (None, Some(regex("^b$")))
    );
    assert!(matches!(
        EncryptionRules::for_new_file(&Options::new().with_unencrypted_regex("(")),
        Err(Error::InvalidRule { reason }) if reason.contains("unencrypted_regex")
    ));
}

#[test]
fn one_rule_at_most() {
    assert!(EncryptionRules::new_file().check().is_ok());
    let two = EncryptionRules {
        encrypted_regex: Some(regex("a")),
        ..EncryptionRules::new_file()
    };
    assert!(two.check().is_err());
}

#[test]
fn mac_holds_every_value_unless_mac_only_encrypted() {
    let mut rules = EncryptionRules::new_file();
    assert!(rules.in_mac(false));
    rules.mac_only_encrypted = true;
    assert!(!rules.in_mac(false) && rules.in_mac(true));
}
