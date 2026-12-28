//! Encrypting a document, whatever its author wrote in it.

use std::str;

use sops_mini::{
    Format, Identities, Options, decrypt, decrypt_binary, encrypt, encrypt_binary, rotate,
};

use crate::keys::{identity, recipient};
use crate::tree::Node;

/// Keys ending with this keep their value in clear (the default rule of sops).
const CLEAR_SUFFIX: &str = "_unencrypted";

/// Takes the input as a clear document, in every format. When it can be encrypted:
/// - no value is left in clear, except under the keys that ask for it;
/// - the encrypted file has the structure of the document;
/// - decrypting it gives the same values, also after a rotation of the data key.
pub fn check(input: &[u8]) {
    let encrypted = encrypt_binary(input, &recipient(), &Identities::new(), &Options::new())
        .expect("any content can be encrypted as a binary file");
    let decrypted = decrypt_binary(&encrypted, &identity()).expect("a file just encrypted opens");
    assert!(decrypted == input, "binary content changed");

    if let Ok(input) = str::from_utf8(input) {
        for format in [Format::Yaml, Format::Json, Format::Toml] {
            check_document(input, format);
        }
    }
}

fn check_document(clear: &str, format: Format) {
    let (recipient, identity) = (recipient(), identity());
    let Ok(encrypted) = encrypt(
        clear,
        format,
        &recipient,
        &Identities::new(),
        &Options::new(),
    ) else {
        return;
    };
    let original = Node::parse(clear, format)
        .unwrap_or_else(|| panic!("encrypted, but the document is not valid {format}"));

    let mut written = Node::parse(&encrypted, format)
        .unwrap_or_else(|| panic!("the encrypted file is not valid {format}:\n{encrypted}"));
    let Node::Map(entries) = &mut written else {
        panic!("the encrypted file is not a map:\n{encrypted}");
    };
    entries.retain(|(key, _)| key != "sops");
    assert_encrypted(&written, &encrypted);
    assert_same_structure(&original, &written, &encrypted);

    let decrypted = decrypt(&encrypted, format, &identity)
        .unwrap_or_else(|error| panic!("a file just encrypted does not open: {error}"));
    assert_same_values(&original, &decrypted, format);

    let rotated = rotate(&encrypted, format, &identity, &recipient, &Options::new())
        .unwrap_or_else(|error| panic!("a file just encrypted cannot be rotated: {error}"));
    let decrypted = decrypt(&rotated, format, &identity)
        .unwrap_or_else(|error| panic!("a rotated file does not open: {error}"));
    assert_same_values(&original, &decrypted, format);
}

fn assert_encrypted(document: &Node, text: &str) {
    document.walk(&mut Vec::new(), &mut |path, scalar| {
        let clear = path.iter().any(|key| key.ends_with(CLEAR_SUFFIX));
        // sops leaves empty strings as they are.
        assert!(
            clear || scalar.text.is_empty() || scalar.text.starts_with("ENC[AES256_GCM,"),
            "value left in clear at {path:?}:\n{text}"
        );
    });
}

fn assert_same_structure(original: &Node, written: &Node, text: &str) {
    let same = match (original, written) {
        (Node::Null, Node::Null) | (Node::Scalar(_), Node::Scalar(_)) => true,
        (Node::List(before), Node::List(after)) => {
            for (before, after) in before.iter().zip(after) {
                assert_same_structure(before, after, text);
            }
            before.len() == after.len()
        }
        (Node::Map(before), Node::Map(after)) => {
            for ((_, before), (_, after)) in before.iter().zip(after) {
                assert_same_structure(before, after, text);
            }
            before
                .iter()
                .map(|(key, _)| key)
                .eq(after.iter().map(|(key, _)| key))
        }
        _ => false,
    };
    assert!(same, "the structure of the document changed:\n{text}");
}

fn assert_same_values(original: &Node, decrypted: &str, format: Format) {
    let found = Node::parse(decrypted, format)
        .unwrap_or_else(|| panic!("the decrypted text is not valid {format}:\n{decrypted}"));
    let same = if format == Format::Yaml {
        found.scalars_of_sops() == original.scalars_of_sops()
    } else {
        found == *original
    };
    assert!(
        same,
        "decrypted values differ:\n{found:?}\nfrom the original:\n{original:?}"
    );
}
