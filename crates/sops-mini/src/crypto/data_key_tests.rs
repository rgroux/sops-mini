use super::{DATA_KEY_LEN, DataKey};

#[test]
fn generated_keys_differ_and_have_the_right_length() {
    let (first, second) = (DataKey::generate().unwrap(), DataKey::generate().unwrap());
    assert_eq!(first.as_bytes().len(), DATA_KEY_LEN);
    assert_ne!(first, second);
}

#[test]
fn keys_are_built_only_from_32_bytes() {
    let bytes = [7_u8; DATA_KEY_LEN];
    assert_eq!(DataKey::from_slice(&bytes).unwrap().as_bytes(), &bytes);
    assert!(DataKey::from_slice(&bytes[..31]).is_none());
    assert!(DataKey::from_slice(&[0; 33]).is_none());
}

#[test]
fn debug_output_never_shows_the_key() {
    let key = DataKey::from_slice(&[0xAB; DATA_KEY_LEN]).unwrap();
    let shown = format!("{key:?}");
    assert_eq!(shown, "DataKey(<redacted>)");
    assert!(!shown.to_lowercase().contains("ab"));
}
