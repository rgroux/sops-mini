//! New documents with `encrypted_regex` / `unencrypted_regex`: only the values chosen by the rule are
//! encrypted, the rule is written in the metadata, and later writes keep it.

use sops_mini::{Error, Format, Identities, Options, Recipients, decrypt, encrypt, reencrypt};

use crate::support::{identities, recipient};

const CLEAR: &str = "db:\n  host: db.local\n  password: s3cret\napi:\n  token: abc\n";

fn one() -> Recipients {
    Recipients::new().with_age(recipient("age-classic-1"))
}

#[test]
fn encrypt_with_rules() {
    let key = identities("age-classic-1");

    let file = encrypt(
        CLEAR,
        Format::Yaml,
        &one(),
        &Identities::new(),
        &Options::new().with_encrypted_regex("^(password|token)$"),
    )
    .unwrap();
    assert!(file.contains("  host: db.local\n  password: ENC[AES256_GCM,"));
    assert!(file.contains("  token: ENC[AES256_GCM,"));
    assert!(file.contains("    encrypted_regex: \"^(password|token)$\"\n"));
    assert!(!file.contains("unencrypted_suffix"));
    assert_eq!(decrypt(&file, Format::Yaml, &key).unwrap(), CLEAR);

    // The rule of the file is kept by later writes.
    let edited = reencrypt(&file, &CLEAR.replace("abc", "xyz"), Format::Yaml, &key).unwrap();
    assert!(edited.contains("  host: db.local\n") && edited.contains("encrypted_regex"));

    let file = encrypt(
        CLEAR,
        Format::Yaml,
        &one(),
        &Identities::new(),
        &Options::new().with_unencrypted_regex("^host$"),
    )
    .unwrap();
    assert!(file.contains("  host: db.local\n  password: ENC[AES256_GCM,"));
    assert!(file.contains("    unencrypted_regex: \"^host$\"\n"));
    assert_eq!(decrypt(&file, Format::Yaml, &key).unwrap(), CLEAR);

    // An invalid pattern is refused before anything is written.
    assert!(matches!(
        encrypt(
            CLEAR,
            Format::Yaml,
            &one(),
            &Identities::new(),
            &Options::new().with_encrypted_regex("(")
        ),
        Err(Error::InvalidRule { .. })
    ));

    #[cfg(feature = "json")]
    {
        let json = "{\"db\": {\"host\": \"db.local\", \"password\": \"s3cret\"}}";
        let options = Options::new().with_encrypted_regex("^password$");
        let file = encrypt(json, Format::Json, &one(), &Identities::new(), &options).unwrap();
        assert!(file.contains("\t\t\"host\": \"db.local\",\n\t\t\"password\": \"ENC[AES256_GCM,"));
        assert!(file.contains("\t\t\"encrypted_regex\": \"^password$\",\n"));
        assert!(
            decrypt(&file, Format::Json, &key)
                .unwrap()
                .contains("\"s3cret\"")
        );
    }

    #[cfg(feature = "toml")]
    {
        let toml = "[db]\nhost = \"db.local\"\npassword = \"s3cret\"\n";
        let options = Options::new().with_unencrypted_regex("^host$");
        let file = encrypt(toml, Format::Toml, &one(), &Identities::new(), &options).unwrap();
        assert!(file.contains("host = \"db.local\"\npassword = \"ENC[AES256_GCM,"));
        assert!(file.contains("unencrypted_regex = \"^host$\"\n"));
        assert_eq!(decrypt(&file, Format::Toml, &key).unwrap(), toml);
    }
}
