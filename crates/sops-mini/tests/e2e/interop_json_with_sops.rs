//! JSON interoperability with the real `sops` binary (`SOPS_BIN`, else `sops` on `PATH`; run with
//! `--ignored`): `sops` decrypts JSON files written by sops-mini to the same text as the files it writes
//! itself, edits them, and sops-mini reads the result.

use std::env;
use std::fs;

use sops_mini::{
    Format, Identities, Options, Recipients, decrypt, encrypt, reencrypt, update_recipients,
};

use crate::support::{identities, recipient, reference, run_sops, sops_bin};

#[test]
#[ignore = "needs the sops binary (SOPS_BIN, else PATH): run with --ignored or `cargo xtask interop`"]
fn interop_json_with_sops() {
    let sops = sops_bin();
    let work = env::temp_dir().join(format!("sops-mini-interop-json-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();
    let key = "age-classic-1";
    let one = Recipients::new().with_age(recipient(key));

    for case in ["json-01-types", "json-02-nested", "json-03-empty"] {
        let clear = reference(&format!("clear/{case}.json"));
        let encrypted = encrypt(
            &clear,
            Format::Json,
            &one,
            &Identities::new(),
            &Options::new(),
        )
        .unwrap();
        let file = work.join(format!("{case}.json"));
        fs::write(&file, &encrypted).unwrap();
        let file_arg = file.to_str().unwrap();

        // sops reads a file written by sops-mini: same text as for its own file.
        assert_eq!(
            run_sops(&sops, key, &["decrypt", file_arg]),
            reference(&format!("decrypted/{case}.json")),
            "{case}"
        );

        // sops edits it; sops-mini reads the edited file.
        run_sops(
            &sops,
            key,
            &["set", file_arg, "[\"added_by_sops\"]", "\"yes\""],
        );
        let edited = fs::read_to_string(&file).unwrap();
        let by_mini = decrypt(&edited, Format::Json, &identities(key)).unwrap();
        assert!(by_mini.contains("\t\"added_by_sops\": \"yes\""), "{case}");
    }

    // Files rewritten by sops-mini stay readable by sops.
    let file = work.join("rewritten.json");
    let file_arg = file.to_str().unwrap();
    let encrypted = encrypt(
        "{\"a\": 1}",
        Format::Json,
        &one,
        &Identities::new(),
        &Options::new(),
    )
    .unwrap();
    let edited = reencrypt(&encrypted, "{\"a\": 2}", Format::Json, &identities(key)).unwrap();
    let both = one.with_age(recipient("age-classic-2"));
    let shared = update_recipients(
        &edited,
        Format::Json,
        &identities(key),
        &both,
        &Options::new(),
    )
    .unwrap();
    fs::write(&file, &shared).unwrap();
    for reader in ["age-classic-1", "age-classic-2"] {
        assert_eq!(
            run_sops(&sops, reader, &["decrypt", file_arg]),
            "{\n\t\"a\": 2\n}\n",
            "{reader}"
        );
    }
    fs::remove_dir_all(&work).unwrap();
}
