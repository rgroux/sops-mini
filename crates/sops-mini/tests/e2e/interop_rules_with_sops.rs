//! Encryption rules against the real `sops` binary (`SOPS_BIN`, else `sops` on `PATH`; run with
//! `--ignored`): files written by sops-mini with `encrypted_regex` / `unencrypted_regex` decrypt with
//! sops, and a `mac_only_encrypted` file of sops rewritten by sops-mini stays valid for sops.

use std::env;
use std::fs;

use sops_mini::{Format, Identities, Options, Recipients, encrypt, reencrypt, update_recipients};

use crate::support::{
    assert_same_document, encrypted, identities, recipient, reference, run_sops, sops_bin,
};

#[test]
#[ignore = "needs the sops binary (SOPS_BIN, else PATH): run with --ignored or `cargo xtask interop`"]
fn interop_rules_with_sops() {
    let sops = sops_bin();
    let work = env::temp_dir().join(format!("sops-mini-interop-rules-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();
    let key = "age-classic-1";
    let one = Recipients::new().with_age(recipient(key));
    let clear = reference("clear/19-rules.yaml");

    for (name, options) in [
        (
            "encrypted",
            Options::new().with_encrypted_regex("^(password|token)$"),
        ),
        (
            "unencrypted",
            Options::new().with_unencrypted_regex("^(host|port|url)$"),
        ),
    ] {
        let file = work.join(format!("{name}.yaml"));
        let written = encrypt(&clear, Format::Yaml, &one, &Identities::new(), &options).unwrap();
        fs::write(&file, &written).unwrap();
        let by_sops = run_sops(&sops, key, &["decrypt", file.to_str().unwrap()]);
        assert_same_document(&by_sops, &clear, name);

        // sops adds a value under the rule; sops-mini reads the result.
        run_sops(
            &sops,
            key,
            &[
                "set",
                file.to_str().unwrap(),
                "[\"api\"][\"token\"]",
                "\"new\"",
            ],
        );
        let edited = fs::read_to_string(&file).unwrap();
        let by_mini = sops_mini::decrypt(&edited, Format::Yaml, &identities(key)).unwrap();
        assert!(by_mini.contains("token: new"), "{name}");
    }

    // JSON with a rule.
    #[cfg(feature = "json")]
    {
        let json = reference("clear/json-02-nested.json");
        let file = work.join("rules.json");
        let options = Options::new().with_encrypted_regex("^(bind_password|token)$");
        fs::write(
            &file,
            encrypt(&json, Format::Json, &one, &Identities::new(), &options).unwrap(),
        )
        .unwrap();
        assert_eq!(
            run_sops(&sops, key, &["decrypt", file.to_str().unwrap()]),
            reference("decrypted/json-02-nested.json")
        );
    }

    // A `mac_only_encrypted` file of sops, rewritten by sops-mini: new values, then a second key.
    let original = encrypted("23-mac-only-encrypted");
    let changed = clear
        .replace("s3cret", "n3w")
        .replace("db.local", "db.example");
    let edited = reencrypt(&original, &changed, Format::Yaml, &identities(key)).unwrap();
    let both = one.with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &edited,
        Format::Yaml,
        &identities(key),
        &both,
        &Options::new(),
    )
    .unwrap();
    let file = work.join("mac-only.yaml");
    fs::write(&file, &shared).unwrap();
    for reader in ["age-classic-1", "age-classic-2"] {
        let by_sops = run_sops(&sops, reader, &["decrypt", file.to_str().unwrap()]);
        assert_same_document(&by_sops, &changed, reader);
    }
    fs::remove_dir_all(&work).unwrap();
}
