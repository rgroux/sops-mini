//! Inputs outside the scope of sops-mini are refused with a typed error, never half-processed.

use sops_mini::{Error, Format, decrypt};

use crate::support::{encrypted, identities};

#[test]
fn decrypt_refuses_unsupported() {
    let key = identities("age-classic-1");
    let original = encrypted("01-flat");

    assert_eq!(decrypt("a: 1\n", Format::Yaml, &key), Err(Error::NotSops));

    let pgp = original.replacen(
        "sops:\n",
        "sops:\n    pgp:\n        - fp: 85D77543B3D624B6\n",
        1,
    );
    assert_eq!(
        decrypt(&pgp, Format::Yaml, &key),
        Err(Error::Unsupported {
            what: "`pgp` keys".to_owned()
        })
    );

    let suffix = original.replacen("sops:\n", "sops:\n    encrypted_suffix: _secret\n", 1);
    assert!(matches!(
        decrypt(&suffix, Format::Yaml, &key),
        Err(Error::Unsupported { .. })
    ));
    // A second rule next to `unencrypted_suffix`, which sops refuses too.
    let regex = original.replacen("sops:\n", "sops:\n    encrypted_regex: ^password$\n", 1);
    assert!(matches!(
        decrypt(&regex, Format::Yaml, &key),
        Err(Error::Corrupted { .. })
    ));

    let cipher = original.replacen("greeting: ENC[AES256_GCM,", "greeting: ENC[CHACHA20,", 1);
    assert_eq!(
        decrypt(&cipher, Format::Yaml, &key),
        Err(Error::Unsupported {
            what: "cipher `CHACHA20`".to_owned()
        })
    );

    // A YAML file read as TOML: refused (TOML syntax error, or TOML support disabled).
    assert!(matches!(
        decrypt(&original, Format::Toml, &key),
        Err(Error::Parse { .. } | Error::Unsupported { .. })
    ));
}
