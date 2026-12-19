use super::{AuthenticationFailed, decrypt, encrypt};
use crate::crypto::data_key::DataKey;
use crate::format::value_type::ValueType;

#[test]
fn round_trip() {
    let key = DataKey::generate().unwrap();
    let value = encrypt(&key, b"s3cret", b"ldap:bind_password:", ValueType::Str).unwrap();
    assert_eq!(value.data.len(), 6);
    assert_eq!(value.value_type, ValueType::Str);
    assert_eq!(
        &*decrypt(&key, &value, b"ldap:bind_password:").unwrap(),
        b"s3cret"
    );
}

#[test]
fn every_encryption_uses_a_new_iv() {
    let key = DataKey::generate().unwrap();
    let first = encrypt(&key, b"same", b"a:", ValueType::Str).unwrap();
    let second = encrypt(&key, b"same", b"a:", ValueType::Str).unwrap();
    assert_ne!(first.iv, second.iv);
    assert_ne!(first.data, second.data);
}

#[test]
fn moved_value_fails_authentication() {
    // The path is the additional data: a value copied under another key must not decrypt.
    let key = DataKey::generate().unwrap();
    let value = encrypt(&key, b"s3cret", b"a:", ValueType::Str).unwrap();
    assert_eq!(decrypt(&key, &value, b"b:"), Err(AuthenticationFailed));
}

#[test]
fn modified_data_tag_or_key_fails_authentication() {
    let key = DataKey::generate().unwrap();
    let value = encrypt(&key, b"s3cret", b"a:", ValueType::Str).unwrap();

    let mut data = value.clone();
    data.data[0] ^= 1;
    assert_eq!(decrypt(&key, &data, b"a:"), Err(AuthenticationFailed));

    let mut tag = value.clone();
    tag.tag[15] ^= 1;
    assert_eq!(decrypt(&key, &tag, b"a:"), Err(AuthenticationFailed));

    let mut iv = value.clone();
    iv.iv[0] ^= 1;
    assert_eq!(decrypt(&key, &iv, b"a:"), Err(AuthenticationFailed));

    let other_key = DataKey::generate().unwrap();
    assert_eq!(
        decrypt(&other_key, &value, b"a:"),
        Err(AuthenticationFailed)
    );
}
