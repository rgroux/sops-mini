//! Every binary file written by sops decrypts to the exact bytes of `sops decrypt`, through
//! `decrypt_binary` and, for UTF-8 contents, through `decrypt` with `Format::Binary`.

use sops_mini::{Error, Format, decrypt, decrypt_binary, recipients};

use crate::support::{identities, recipient, reference, reference_bytes};

#[test]
fn decrypt_binary_reference_files() {
    for (case, key) in [
        ("binary-01-bytes", "age-classic-1"),
        ("binary-02-empty", "age-classic-1"),
        ("binary-03-pq", "age-pq-1"),
    ] {
        let encrypted = reference(&format!("encrypted/{case}.enc"));
        let expected = reference_bytes(&format!("decrypted/{case}.bin"));
        let content = decrypt_binary(&encrypted, &identities(key))
            .unwrap_or_else(|error| panic!("{case}: {error}"));
        assert_eq!(content, expected, "{case}");
        let listed = recipients(&encrypted, Format::Binary).unwrap();
        assert_eq!(listed.age(), [recipient(key)], "{case}");
    }

    // The string API gives text contents, and refuses others with a pointer to `decrypt_binary`.
    let empty = reference("encrypted/binary-02-empty.enc");
    assert_eq!(
        decrypt(&empty, Format::Binary, &identities("age-classic-1")).unwrap(),
        ""
    );
    let bytes = reference("encrypted/binary-01-bytes.enc");
    assert!(matches!(
        decrypt(&bytes, Format::Binary, &identities("age-classic-1")),
        Err(Error::Unsupported { what }) if what.contains("decrypt_binary")
    ));
}
