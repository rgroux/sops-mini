use super::Toml;
use crate::format::value_type::ValueType;
use crate::test_support::{
    decrypt_text, encrypt_text, identity, recipient, reencrypt_text, seal_with_key_of,
};
use crate::{Error, Format, Identities, Recipients};

const CLEAR: &str = r#"# Service configuration
title = "my-app" # trailing comment
port = 8443
ratio = 0.75
enabled = true
started = 2026-12-15T08:00:00Z
empty = ""
public_unencrypted = "clear"

[ldap]
# bind account
bind_dn = "cn=salt,dc=example"
bind_password = "s3cret"
servers = ["ldap1", "ldap2"]
tls = { verify = true, ca = "/etc/ssl/ca.pem" }

[[masters]]
name = "master-1"
token = "token-1"

[[masters]]
name = "master-2"
token = "token-2"
"#;

fn encrypted() -> String {
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    encrypt_text::<Toml>(CLEAR, &recipients).unwrap()
}

fn key() -> Identities {
    Identities::new().with_age(identity("age-classic-1"))
}

#[test]
fn round_trip_keeps_the_document_byte_for_byte() {
    let decrypted = decrypt_text::<Toml>(&encrypted(), &key()).unwrap();
    assert_eq!(decrypted, CLEAR);
}

#[test]
fn values_are_encrypted_comments_and_layout_kept() {
    let file = encrypted();
    assert!(file.starts_with("# Service configuration\ntitle = \"ENC[AES256_GCM,"));
    assert!(file.contains(",type:str]\" # trailing comment\nport = \"ENC[AES256_GCM,"));
    assert!(file.contains(",type:datetime]\"\nempty = \"\"\npublic_unencrypted = \"clear\"\n"));
    assert!(file.contains("\n# bind account\n"));
    assert!(file.contains("\n[sops]\nlastmodified = \""));
    assert!(file.contains("\n[[sops.age]]\nenc = '''\n-----BEGIN AGE ENCRYPTED FILE-----\n"));
    assert!(file.contains("-----END AGE ENCRYPTED FILE-----\n'''\nrecipient = \"age1"));
    assert!(!file.contains("s3cret"));
}

#[test]
fn moved_value_fails_and_mac_is_checked() {
    let file = encrypted();
    let moved = file.replacen("bind_dn = ", "renamed = ", 1);
    assert!(matches!(
        decrypt_text::<Toml>(&moved, &key()),
        Err(Error::Corrupted { .. })
    ));
    let lastmodified = file.replacen("lastmodified = \"20", "lastmodified = \"19", 1);
    assert_eq!(
        decrypt_text::<Toml>(&lastmodified, &key()).err(),
        Some(Error::MacMismatch)
    );
}

/// sops writes comments only in YAML files: a value of the comment type in TOML is damage.
#[test]
fn comment_type_value_is_refused() {
    let file = encrypted();
    let comment = seal_with_key_of::<Toml>(&file, &key(), b"x", "port:", ValueType::Comment);
    let start = file.find("port = ").unwrap() + "port = ".len();
    let end = start + file[start..].find('\n').unwrap();
    let file = format!("{}\"{comment}\"{}", &file[..start], &file[end..]);
    assert!(matches!(
        decrypt_text::<Toml>(&file, &key()),
        Err(Error::Corrupted { path, reason }) if path == "port" && reason == "comment type in a TOML file"
    ));
}

#[test]
fn reencrypt_and_refusals() {
    let file = encrypted();
    let updated = reencrypt_text::<Toml>(&file, "a = 1\n", &key()).unwrap();
    assert_eq!(decrypt_text::<Toml>(&updated, &key()).unwrap(), "a = 1\n");
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    assert_eq!(
        encrypt_text::<Toml>(&file, &recipients),
        Err(Error::AlreadyEncrypted)
    );
    assert_eq!(
        decrypt_text::<Toml>("a = 1\n", &key()).err(),
        Some(Error::NotSops)
    );
    assert!(matches!(
        decrypt_text::<Toml>("a = \n", &key()),
        Err(Error::Parse {
            format: Format::Toml,
            line: Some(1),
            ..
        })
    ));
}
