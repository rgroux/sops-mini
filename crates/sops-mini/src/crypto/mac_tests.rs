use sha2::{Digest as _, Sha256, Sha512};

use super::{MAC_ONLY_ENCRYPTED_INITIALIZATION, Mac, matches};
use crate::crypto::hex;

/// SHA-512 of "abc" (FIPS 180-2 test vector), upper-case.
const SHA512_ABC: &str = "DDAF35A193617ABACC417349AE20413112E6FA4E89A97EA20A9EEEE64B55D39A\
2192992A274FC1A836BA3C23A3FEEBBD454D4423643CE80E2A9AC94FA54CA49F";

#[test]
fn hash_of_values_in_order() {
    let mut mac = Mac::new(false);
    mac.update(b"a");
    mac.update(b"bc");
    assert_eq!(mac.finish(), SHA512_ABC);
}

#[test]
fn comparison() {
    assert!(matches(SHA512_ABC, SHA512_ABC.as_bytes()));
    assert!(!matches(SHA512_ABC, SHA512_ABC.to_lowercase().as_bytes()));
    assert!(!matches(SHA512_ABC, &SHA512_ABC.as_bytes()[1..]));
}

#[test]
fn mac_only_encrypted_starts_with_the_initialization_of_sops() {
    // sops: the SHA-256 digest of "sops".
    assert_eq!(
        MAC_ONLY_ENCRYPTED_INITIALIZATION.as_slice(),
        Sha256::digest(b"sops").as_slice()
    );
    let mut mac = Mac::new(true);
    mac.update(b"abc");
    let mut expected = Sha512::new();
    expected.update(MAC_ONLY_ENCRYPTED_INITIALIZATION);
    expected.update(b"abc");
    assert_eq!(mac.finish(), hex::encode_upper(&expected.finalize()));
}
