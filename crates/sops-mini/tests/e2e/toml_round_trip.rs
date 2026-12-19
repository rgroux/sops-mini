//! TOML files (feature `toml`, sops-mini extension): encryption with classic or post-quantum keys,
//! byte-for-byte decryption, recipients listing and update.

use std::path::Path;

use sops_mini::{
    Format, Identities, Options, Recipients, decrypt, detect_format, encrypt, recipients,
    update_recipients,
};

use crate::support::{identities, recipient};

const CLEAR: &str = r#"# my-app secrets
[ldap]
bind_dn = "cn=salt,dc=example,dc=org"
bind_password = "bind-secret" # rotated yearly

[oidc]
client_secret = "oidc-secret"
scopes = ["openid", "profile"]
expires = 2027-01-01

[[salt.masters]]
name = "salt1"
port = 8000
"#;

#[test]
fn toml_round_trip() {
    let format = detect_format(Path::new("secrets.toml")).unwrap();
    assert_eq!(format, Format::Toml);

    for key in ["age-classic-1", "age-pq-1"] {
        let to = Recipients::new().with_age(recipient(key));
        let file = encrypt(CLEAR, format, &to, &Identities::new(), &Options::new()).unwrap();
        assert!(!file.contains("bind-secret"));
        assert!(file.contains("# rotated yearly"));
        assert_eq!(decrypt(&file, format, &identities(key)).unwrap(), CLEAR);
        assert_eq!(recipients(&file, format).unwrap().age(), [recipient(key)]);
    }

    let to = Recipients::new().with_age(recipient("age-classic-1"));
    let file = encrypt(CLEAR, format, &to, &Identities::new(), &Options::new()).unwrap();
    let both = to.with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &file,
        format,
        &identities("age-classic-1"),
        &both,
        &Options::new(),
    )
    .unwrap();
    assert_eq!(
        decrypt(&shared, format, &identities("age-classic-2")).unwrap(),
        CLEAR
    );
}
