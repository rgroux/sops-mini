//! Binary interoperability with the real `sops` binary (`SOPS_BIN`, else `sops` on `PATH`; run with
//! `--ignored`): `sops` decrypts binary files written by sops-mini to the same bytes, and files
//! rewritten by sops-mini stay readable by sops.

use std::env;
use std::fs;
use std::process::Command;

use sops_mini::{
    Format, Identities, Options, Recipients, encrypt_binary, reencrypt_binary, update_recipients,
};

use crate::support::{identities, key_path, recipient, reference_bytes, sops_bin};

/// `sops decrypt` of a file, as bytes.
fn sops_decrypt(sops: &std::path::Path, key: &str, file: &std::path::Path) -> Vec<u8> {
    let output = Command::new(sops)
        .args([
            "decrypt",
            "--input-type",
            "binary",
            "--output-type",
            "binary",
        ])
        .arg(file)
        .env("SOPS_AGE_KEY_FILE", key_path(key))
        .env_remove("SOPS_AGE_KEY")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "sops decrypt failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
#[ignore = "needs the sops binary (SOPS_BIN, else PATH): run with --ignored or `cargo xtask interop`"]
fn interop_binary_with_sops() {
    let sops = sops_bin();
    let work = env::temp_dir().join(format!("sops-mini-interop-binary-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();
    let key = "age-classic-1";
    let one = Recipients::new().with_age(recipient(key));

    for case in ["binary-01-bytes", "binary-02-empty"] {
        let content = reference_bytes(&format!("clear/{case}.bin"));
        let encrypted =
            encrypt_binary(&content, &one, &Identities::new(), &Options::new()).unwrap();
        let file = work.join(format!("{case}.enc"));
        fs::write(&file, &encrypted).unwrap();
        assert_eq!(sops_decrypt(&sops, key, &file), content, "{case}");
    }

    // Rewritten by sops-mini (new content, then a second recipient): still readable by sops.
    let file = work.join("rewritten.enc");
    let encrypted = encrypt_binary(b"first", &one, &Identities::new(), &Options::new()).unwrap();
    let edited = reencrypt_binary(&encrypted, b"second\x00", &identities(key)).unwrap();
    let both = one.with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &edited,
        Format::Binary,
        &identities(key),
        &both,
        &Options::new(),
    )
    .unwrap();
    fs::write(&file, &shared).unwrap();
    for reader in ["age-classic-1", "age-classic-2"] {
        assert_eq!(
            sops_decrypt(&sops, reader, &file),
            b"second\x00",
            "{reader}"
        );
    }
    fs::remove_dir_all(&work).unwrap();
}
