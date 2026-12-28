//! Interoperability with the real `sops` binary (`SOPS_BIN`, else `sops` on `PATH`; run with
//! `--ignored`):
//! `sops` decrypts files written by sops-mini (`encrypt`, `reencrypt`, `update_recipients`), edits
//! them, and sops-mini reads the result. An empty document (`{}`) is checked in both directions.

use std::env;
use std::fs;
use std::path::Path;

use sops_mini::{
    Format, Identities, Options, Recipients, decrypt, encrypt, reencrypt, rotate, update_recipients,
};

use crate::support::{assert_same_document, identities, recipient, reference, run_sops, sops_bin};

#[test]
#[ignore = "needs the sops binary (SOPS_BIN, else PATH): run with --ignored or `cargo xtask interop`"]
fn interop_with_sops() {
    let sops_bin = sops_bin();
    let work = env::temp_dir().join(format!("sops-mini-interop-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();

    for (key, input) in [
        ("age-classic-1", "01-flat"),
        ("age-classic-1", "02-nested"),
        ("age-classic-1", "03-lists"),
        ("age-classic-1", "04-types"),
        ("age-classic-1", "05-empty"),
        ("age-classic-1", "06-unicode"),
        ("age-classic-1", "07-multiline"),
        ("age-classic-1", "08-comments"),
        ("age-classic-1", "09-unencrypted-suffix"),
        ("age-classic-1", "24-dates"),
        ("age-pq-1", "03-lists"),
        ("age-pq-1", "04-types"),
    ] {
        let clear = reference(&format!("clear/{input}.yaml"));
        let recipients = Recipients::new().with_age(recipient(key));
        let encrypted = encrypt(
            &clear,
            Format::Yaml,
            &recipients,
            &Identities::new(),
            &Options::new(),
        )
        .unwrap();
        let file = work.join(format!("{input}.yaml"));
        fs::write(&file, &encrypted).unwrap();
        let file_arg = file.to_str().unwrap();

        // sops reads a file written by sops-mini.
        let by_sops = run_sops(&sops_bin, key, &["decrypt", file_arg]);
        let expected = if input == "24-dates" {
            // Not the text of the clear file: dates come back in RFC 3339.
            reference(&format!("decrypted/{input}.yaml"))
        } else {
            clear
        };
        assert_same_document(&by_sops, &expected, input);

        // sops edits it; sops-mini reads the edited file.
        run_sops(
            &sops_bin,
            key,
            &["set", file_arg, "[\"added_by_sops\"]", "\"yes\""],
        );
        let edited = fs::read_to_string(&file).unwrap();
        let by_mini = decrypt(&edited, Format::Yaml, &identities(key)).unwrap();
        assert!(by_mini.contains("added_by_sops: yes"), "{input}");
    }

    // Files rewritten by sops-mini stay readable by sops.
    let file = work.join("rewritten.yaml");
    let file_arg = file.to_str().unwrap();
    let first = Recipients::new().with_age(recipient("age-classic-1"));
    let encrypted = encrypt(
        "a: 1\nb: two\n",
        Format::Yaml,
        &first,
        &Identities::new(),
        &Options::new(),
    )
    .unwrap();
    let edited = reencrypt(
        &encrypted,
        "a: 2\nb: three\n",
        Format::Yaml,
        &identities("age-classic-1"),
    )
    .unwrap();
    let both = first.with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &edited,
        Format::Yaml,
        &identities("age-classic-1"),
        &both,
        &Options::new(),
    )
    .unwrap();
    fs::write(&file, &shared).unwrap();
    for key in ["age-classic-1", "age-classic-2"] {
        assert_same_document(
            &run_sops(&sops_bin, key, &["decrypt", file_arg]),
            "a: 2\nb: three\n",
            key,
        );
    }

    rotated_for_one_recipient(&sops_bin, &file, &shared);

    empty_document(&sops_bin, &work);
    fs::remove_dir_all(&work).unwrap();
}

/// A new data key, for classic-2 only: sops reads it with classic-2 and refuses classic-1.
fn rotated_for_one_recipient(sops_bin: &Path, file: &Path, shared: &str) {
    let file_arg = file.to_str().unwrap();
    let rotated = rotate(
        shared,
        Format::Yaml,
        &identities("age-classic-2"),
        &Recipients::new().with_age(recipient("age-classic-2")),
        &Options::new(),
    )
    .unwrap();
    fs::write(file, &rotated).unwrap();
    assert_same_document(
        &run_sops(sops_bin, "age-classic-2", &["decrypt", file_arg]),
        "a: 2\nb: three\n",
        "rotated",
    );
    let refused = std::process::Command::new(sops_bin)
        .args(["decrypt", file_arg])
        .env(
            "SOPS_AGE_KEY_FILE",
            crate::support::key_path("age-classic-1"),
        )
        .env_remove("SOPS_AGE_KEY")
        .output()
        .unwrap();
    assert!(!refused.status.success());
}

/// An empty document (`{}`) is written as the `sops` section alone, by sops and by sops-mini, and
/// each reads the file of the other as `{}`. sops can then add a value to the file of sops-mini.
fn empty_document(sops_bin: &Path, work: &Path) {
    let key = "age-classic-1";
    let clear = work.join("empty.yaml");
    fs::write(&clear, "{}\n").unwrap();
    let by_sops = run_sops(
        sops_bin,
        key,
        &["encrypt", "--age", &recipient(key), clear.to_str().unwrap()],
    );
    assert!(by_sops.starts_with("sops:"), "{by_sops}");
    assert_eq!(
        decrypt(&by_sops, Format::Yaml, &identities(key)).unwrap(),
        "{}\n"
    );

    let by_mini = encrypt(
        "{}\n",
        Format::Yaml,
        &Recipients::new().with_age(recipient(key)),
        &Identities::new(),
        &Options::new(),
    )
    .unwrap();
    assert!(by_mini.starts_with("sops:"), "{by_mini}");
    let file = work.join("empty.enc.yaml");
    fs::write(&file, &by_mini).unwrap();
    let file_arg = file.to_str().unwrap();
    assert_eq!(run_sops(sops_bin, key, &["decrypt", file_arg]), "{}\n");

    run_sops(
        sops_bin,
        key,
        &["set", file_arg, "[\"added_by_sops\"]", "\"yes\""],
    );
    let edited = fs::read_to_string(&file).unwrap();
    assert_eq!(
        decrypt(&edited, Format::Yaml, &identities(key)).unwrap(),
        "added_by_sops: yes\n"
    );
}
