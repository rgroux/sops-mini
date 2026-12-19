//! Unit tests of `value.rs`. Whole files are covered by the backends and the end-to-end tests.

use super::{additional_data, corrupted, parse_enc};
use crate::Error;

fn path(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

#[test]
fn additional_data_is_the_path_of_sops() {
    assert_eq!(
        additional_data(&path(&["ldap", "bind_password"])),
        "ldap:bind_password:"
    );
    assert_eq!(additional_data(&[]), ":");
}

#[test]
fn errors_show_the_path_with_dots() {
    assert_eq!(
        corrupted(&path(&["ldap", "bind_password"]), "bad"),
        Error::Corrupted {
            path: "ldap.bind_password".to_owned(),
            reason: "bad".to_owned()
        }
    );
}

#[test]
fn unknown_cipher_names_are_shown_only_when_they_look_like_one() {
    let error = parse_enc("ENC[CHACHA20,data:a,iv:b,tag:c,type:str]", &[]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "unsupported by sops-mini: cipher `CHACHA20`"
    );
    // A clear value that happens to start with `ENC[` never appears in the error.
    let error = parse_enc("ENC[my secret,data:a]", &[]).unwrap_err();
    assert!(!error.to_string().contains("secret"), "{error}");
}
