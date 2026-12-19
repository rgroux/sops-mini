use super::{EncValue, EncValueError, is_encrypted};
use crate::format::value_type::ValueType;

/// Value taken from reference file 04-types (sops 3.13.3).
const FROM_SOPS: &str = "ENC[AES256_GCM,data:hA==,iv:9hmT3ltmMW7A/JaFlf/131/+wUxQKSNdE0Qne94QUiw=,\
tag:ZnUCaBGl4AjDgm5LVQBA8A==,type:float]";

#[test]
fn sops_value_is_parsed() {
    let value = EncValue::parse(FROM_SOPS).unwrap();
    assert_eq!(value.data, [0x84]);
    assert_eq!(value.iv.len(), 32);
    assert_eq!(value.tag.len(), 16);
    assert_eq!(value.value_type, ValueType::Float);
}

#[test]
fn text_round_trips() {
    assert_eq!(EncValue::parse(FROM_SOPS).unwrap().to_text(), FROM_SOPS);
}

#[test]
fn comment_type_is_read() {
    let text = FROM_SOPS.replace("type:float", "type:comment");
    assert_eq!(
        EncValue::parse(&text).unwrap().value_type,
        ValueType::Comment
    );
}

#[test]
fn other_cipher_is_unsupported() {
    let text = FROM_SOPS.replace("AES256_GCM", "CHACHA20");
    assert_eq!(
        EncValue::parse(&text),
        Err(EncValueError::UnsupportedCipher("CHACHA20".to_owned()))
    );
}

#[test]
fn malformed_values_are_rejected() {
    for text in [
        "plain text",
        "ENC[AES256_GCM,data:hA==]",
        &FROM_SOPS.replace("iv:9hmT3ltmMW7A/JaFlf/131/+wUxQKSNdE0Qne94QUiw=", "iv:AAAA"),
        &FROM_SOPS.replace("tag:", "tog:"),
        &FROM_SOPS.replace("data:hA==", "data:!!"),
        &FROM_SOPS.replace("type:float", "type:binary"),
        &FROM_SOPS.replace("type:float]", "type:float,extra:1]"),
    ] {
        assert!(
            matches!(EncValue::parse(text), Err(EncValueError::Malformed(_))),
            "{text}"
        );
    }
}

#[test]
fn encrypted_prefix_is_detected() {
    assert!(is_encrypted(FROM_SOPS));
    assert!(!is_encrypted("hello"));
}
