use super::encode_upper;

#[test]
fn encodes_upper_case() {
    assert_eq!(encode_upper(&[]), "");
    assert_eq!(encode_upper(&[0x00, 0x0f, 0xa5, 0xff]), "000FA5FF");
}
