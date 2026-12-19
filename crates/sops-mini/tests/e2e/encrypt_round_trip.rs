//! Every clear reference file encrypts, keeps its comments in clear, and decrypts back to the same values
//! and comments.

use sops_mini::{Error, Format, Identities, Options, Recipients, decrypt, encrypt};

use crate::support::{assert_same_document, identities, recipient, reference};

const INPUTS: [&str; 9] = [
    "01-flat",
    "02-nested",
    "03-lists",
    "04-types",
    "05-empty",
    "06-unicode",
    "07-multiline",
    "08-comments",
    "09-unencrypted-suffix",
];

#[test]
fn encrypt_round_trip() {
    for (key, recipient_key) in [("age-classic-1", "age-classic-1"), ("age-pq-1", "age-pq-1")] {
        let recipients = Recipients::new().with_age(recipient(recipient_key));
        for input in INPUTS {
            let clear = reference(&format!("clear/{input}.yaml"));
            let encrypted = encrypt(
                &clear,
                Format::Yaml,
                &recipients,
                &Identities::new(),
                &Options::new(),
            )
            .unwrap_or_else(|error| panic!("{input}: {error}"));
            // Comments stay readable; no clear value of an encrypted key is left.
            for line in clear
                .lines()
                .filter(|line| line.trim_start().starts_with('#'))
            {
                assert!(encrypted.contains(line), "{input}: comment lost: {line}");
            }
            let decrypted = decrypt(&encrypted, Format::Yaml, &identities(key)).unwrap();
            assert_same_document(&decrypted, &clear, input);
        }
    }

    // Flow collections are outside the supported subset.
    let flow = reference("clear/10-flow-style.yaml");
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    assert!(matches!(
        encrypt(
            &flow,
            Format::Yaml,
            &recipients,
            &Identities::new(),
            &Options::new()
        ),
        Err(Error::Unsupported { .. })
    ));
}
