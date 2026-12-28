use super::Json;
use crate::format::value_type::ValueType;
use crate::test_support::{
    decrypt_text, encrypt_text, identity, recipient, reencrypt_text, seal_with_key_of,
};
use crate::tree::operations;
use crate::{Error, Format, Identities, Options, Recipients};

/// A document already in the layout of sops: decryption gives it back byte for byte.
const CLEAR: &str = "{\n\t\"user\": \"salt\",\n\t\"password\": \"s3cret\",\n\t\"port\": 5432,\n\t\"ratio\": 1.5,\n\t\"enabled\": true,\n\t\"nothing\": null,\n\t\"empty\": \"\",\n\t\"list\": [\n\t\t\"a\",\n\t\t{\n\t\t\t\"k\": \"v\"\n\t\t},\n\t\t[]\n\t],\n\t\"token_unencrypted\": \"clear\"\n}\n";

fn encrypted() -> String {
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    encrypt_text::<Json>(CLEAR, &recipients).unwrap()
}

fn key() -> Identities {
    Identities::new().with_age(identity("age-classic-1"))
}

#[test]
fn round_trip_gives_the_document_back() {
    let decrypted = decrypt_text::<Json>(&encrypted(), &key()).unwrap();
    assert_eq!(decrypted, CLEAR);
}

#[test]
fn values_are_encrypted_like_sops() {
    let file = encrypted();
    assert!(file.starts_with("{\n\t\"user\": \"ENC[AES256_GCM,"));
    assert!(file.contains(",type:int]\",\n\t\"ratio\": \"ENC[AES256_GCM,"));
    assert!(file.contains(",type:bool]\",\n\t\"nothing\": null,\n\t\"empty\": \"\",\n"));
    assert!(file.contains("\t\"token_unencrypted\": \"clear\",\n\t\"sops\": {\n\t\t\"age\": [\n"));
    assert!(file.ends_with("\t\t\"version\": \"3.13.3\"\n\t}\n}\n"));
    assert!(!file.contains("s3cret"));
}

#[test]
fn any_layout_is_read_and_written_in_the_layout_of_sops() {
    let compact = r#"{"a":{"b":[1,2.5]},"c":"<x>"}"#;
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    let file = encrypt_text::<Json>(compact, &recipients).unwrap();
    let decrypted = decrypt_text::<Json>(&file, &key()).unwrap();
    assert_eq!(
        decrypted,
        "{\n\t\"a\": {\n\t\t\"b\": [\n\t\t\t1,\n\t\t\t2.5\n\t\t]\n\t},\n\t\"c\": \"\\u003cx\\u003e\"\n}\n"
    );
}

#[test]
fn moved_or_clear_values_fail() {
    let file = encrypted();
    // Swapping two encrypted values breaks their authentication (the path is the additional data).
    let user = field(&file, "user");
    let password = field(&file, "password");
    let swapped = file
        .replace(&user, "@USER@")
        .replace(&password, &user)
        .replace("@USER@", &password);
    assert!(matches!(
        decrypt_text::<Json>(&swapped, &key()),
        Err(Error::Corrupted { path, .. }) if path == "user"
    ));
    let cleared = file.replace(&user, "\"salt\"");
    assert!(matches!(
        decrypt_text::<Json>(&cleared, &key()),
        Err(Error::Corrupted { path, reason }) if path == "user" && reason.contains("not encrypted")
    ));
}

#[test]
fn reencrypt_and_refusals() {
    let file = encrypted();
    let changed = CLEAR.replace("s3cret", "n3w");
    let updated = reencrypt_text::<Json>(&file, &changed, &key()).unwrap();
    assert_eq!(decrypt_text::<Json>(&updated, &key()).unwrap(), changed);

    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    for (document, expected) in [
        ("[1, 2]", "the top level must be an object"),
        ("{\"a\": ", "syntax error"),
    ] {
        let error = encrypt_text::<Json>(document, &recipients).unwrap_err();
        assert!(
            matches!(&error, Error::Parse { format: Format::Json, reason, .. } if reason.contains(expected)),
            "{error}"
        );
    }
    assert_eq!(
        encrypt_text::<Json>(&file, &recipients),
        Err(Error::AlreadyEncrypted)
    );
    assert_eq!(
        decrypt_text::<Json>("{\"a\": 1}", &key()).map(|_| ()),
        Err(Error::NotSops)
    );
}

/// sops writes comments only in YAML files: a value of the comment type in JSON is damage.
#[test]
fn comment_type_value_is_refused() {
    let file = encrypted();
    let comment = seal_with_key_of::<Json>(&file, &key(), b"x", "user:", ValueType::Comment);
    let file = file.replace(&field(&file, "user"), &format!("\"{comment}\""));
    assert!(matches!(
        decrypt_text::<Json>(&file, &key()),
        Err(Error::Corrupted { path, reason }) if path == "user" && reason == "comment type in a JSON file"
    ));
}

/// The backends work on bytes: a text format refuses content that is not UTF-8.
#[test]
fn content_that_is_not_utf8_is_refused() {
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    let error =
        operations::encrypt::<Json>(b"{\"a\": \"\xff\"}", &recipients, &key(), &Options::new())
            .unwrap_err();
    assert!(
        matches!(&error, Error::Parse { format: Format::Json, reason, .. } if reason == "not UTF-8 text"),
        "{error}"
    );
}

/// The quoted value of a first-level field.
fn field(file: &str, name: &str) -> String {
    let start = file.find(&format!("\t\"{name}\": ")).unwrap() + name.len() + 5;
    let end = start + file[start..].find(",\n").unwrap();
    file[start..end].to_owned()
}

#[test]
fn integers_above_the_signed_range_are_floats_like_in_sops() {
    // sops 3.13.3 gives these values back, encrypted or not.
    let clear = "{\n\t\"big\": 18446744073709551615,\n\t\"big_unencrypted\": 18446744073709551615,\n\t\"mid_unencrypted\": 9007199254740993\n}\n";
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    let file = encrypt_text::<Json>(clear, &recipients).unwrap();
    assert!(file.contains(",type:float]"), "{file}");
    assert!(
        file.contains("\"big_unencrypted\": 18446744073709552000,"),
        "{file}"
    );
    assert_eq!(
        decrypt_text::<Json>(&file, &key()).unwrap(),
        "{\n\t\"big\": 18446744073709552000,\n\t\"big_unencrypted\": 18446744073709552000,\n\t\"mid_unencrypted\": 9007199254740993\n}\n"
    );
}

/// Read one unit off in the last digit, a clear float would change the MAC of the file.
#[test]
fn floats_are_read_exactly() {
    let clear = "{\n\t\"a\": 18.724158270135618,\n\t\"b_unencrypted\": 90.73038322028691\n}\n";
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    let file = encrypt_text::<Json>(clear, &recipients).unwrap();
    assert_eq!(decrypt_text::<Json>(&file, &key()).unwrap(), clear);
}

/// sops keeps both, encrypts both, and both enter the MAC.
#[test]
fn a_key_written_twice_is_kept_twice() {
    let clear = "{\n\t\"a\": \"x\",\n\t\"b\": {\n\t\t\"c\": 1,\n\t\t\"c\": 2\n\t},\n\t\"a\": \"y\",\n\t\"d_unencrypted\": 1,\n\t\"d_unencrypted\": 2\n}\n";
    let recipients = Recipients::new().with_age(recipient("age-classic-1"));
    let file = encrypt_text::<Json>(clear, &recipients).unwrap();
    assert_eq!(file.matches("\"a\": \"ENC[").count(), 2, "{file}");
    assert_eq!(decrypt_text::<Json>(&file, &key()).unwrap(), clear);
}
