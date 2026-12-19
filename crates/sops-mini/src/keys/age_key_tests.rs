//! Unit tests of `age_key.rs`, against data keys wrapped by sops 3.13.3.

use super::{AgeIdentity, AgeRecipient, check_mixing, parse_identities, unwrap};
use crate::crypto::aead;
use crate::crypto::data_key::DataKey;
use crate::format::enc_value::EncValue;
use crate::format::metadata::Metadata;
use crate::test_support::{identity, recipient, reference};
use crate::yaml::metadata;
use crate::{Error, Options};

/// Opens the data key of a reference file and decrypts its MAC: proves that unwrapping and AES-GCM
/// with a 32-byte IV both match sops.
fn mac_of_reference(file: &str, key: &str) -> String {
    let metadata = reference_metadata(file);
    let identities = parse_identities(&[identity(key)]).unwrap();
    let data_key = metadata
        .age
        .iter()
        .find_map(|entry| unwrap(&entry.enc, &identities).unwrap())
        .unwrap();
    let mac = EncValue::parse(&metadata.mac).unwrap();
    let plaintext = aead::decrypt(&data_key, &mac, metadata.lastmodified.as_bytes()).unwrap();
    String::from_utf8(plaintext.to_vec()).unwrap()
}

/// The `sops` section of a YAML reference file.
fn reference_metadata(file: &str) -> Metadata {
    let document = reference(&format!("encrypted/{file}.enc.yaml"));
    let start = document.find("\nsops:\n").unwrap() + 1;
    metadata::parse(&document[start..]).unwrap()
}

fn assert_is_mac(text: &str) {
    assert_eq!(text.len(), 128);
    assert!(
        text.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
    );
}

#[test]
fn classic_key_opens_sops_file() {
    assert_is_mac(&mac_of_reference("01-flat", "age-classic-1"));
}

#[test]
fn post_quantum_key_opens_sops_file() {
    assert_is_mac(&mac_of_reference("13-pq", "age-pq-1"));
}

#[test]
fn each_key_of_a_mixed_file_opens_it() {
    let classic = mac_of_reference("15-mixed", "age-classic-1");
    let post_quantum = mac_of_reference("15-mixed", "age-pq-1");
    assert_eq!(classic, post_quantum);
}

#[test]
fn foreign_identity_does_not_match() {
    let identities = parse_identities(&[identity("age-classic-2")]).unwrap();
    let enc = &reference_metadata("01-flat").age[0].enc;
    assert!(unwrap(enc, &identities).unwrap().is_none());
}

#[test]
fn wrap_and_unwrap_round_trip() {
    for key in ["age-classic-1", "age-pq-1"] {
        let data_key = DataKey::generate().unwrap();
        let wrapped = AgeRecipient::parse(&recipient(key), 0)
            .unwrap()
            .wrap(&data_key)
            .unwrap();
        assert!(wrapped.starts_with("-----BEGIN AGE ENCRYPTED FILE-----"));
        let identities = parse_identities(&[identity(key)]).unwrap();
        assert_eq!(unwrap(&wrapped, &identities).unwrap(), Some(data_key));
    }
}

#[test]
fn invalid_keys_are_reported_without_their_text() {
    let Err(error) = AgeRecipient::parse("age1notakey", 2) else {
        panic!("invalid recipient accepted");
    };
    assert_eq!(
        error,
        Error::InvalidKey {
            what: "age recipient #3".to_owned()
        }
    );
    let Err(error) = AgeIdentity::parse("AGE-SECRET-KEY-1WRONG", 0) else {
        panic!("invalid identity accepted");
    };
    assert!(!error.to_string().contains("WRONG"));
}

#[test]
fn mixing_is_refused_unless_allowed() {
    let recipients = [
        AgeRecipient::parse(&recipient("age-classic-1"), 0).unwrap(),
        AgeRecipient::parse(&recipient("age-pq-1"), 1).unwrap(),
    ];
    assert_eq!(
        check_mixing(&recipients, &Options::new()),
        Err(Error::MixedPostQuantum)
    );
    assert_eq!(
        check_mixing(&recipients, &Options::new().with_allow_mixed_pq(true)),
        Ok(())
    );
    assert_eq!(check_mixing(&recipients[..1], &Options::new()), Ok(()));
}

/// Encrypts `bytes` to an age recipient, binary format.
fn age_binary(recipient_text: &str, bytes: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let recipient: age::pq::Recipient = recipient_text.parse().unwrap();
    let encryptor =
        age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
            .unwrap();
    let mut output = Vec::new();
    let mut writer = encryptor.wrap_output(&mut output).unwrap();
    writer.write_all(bytes).unwrap();
    writer.finish().unwrap();
    output
}

/// ASCII armor of a binary age file, as written in `sops.age.enc`.
fn armor(binary: &[u8]) -> String {
    use age::armor::{ArmoredWriter, Format};
    use std::io::Write as _;
    let mut armored = Vec::new();
    let mut writer = ArmoredWriter::wrap_output(&mut armored, Format::AsciiArmor).unwrap();
    writer.write_all(binary).unwrap();
    writer.finish().unwrap();
    String::from_utf8(armored).unwrap()
}

#[test]
fn tampered_header_is_corrupted_even_with_the_right_identity() {
    let mut binary = age_binary(&recipient("age-pq-1"), &[7; 32]);
    let mac = binary
        .windows(5)
        .position(|window| window == b"\n--- ")
        .unwrap()
        + 5;
    binary[mac] = if binary[mac] == b'A' { b'B' } else { b'A' };
    let identities = parse_identities(&[identity("age-pq-1")]).unwrap();
    assert_eq!(
        unwrap(&armor(&binary), &identities),
        Err(Error::Corrupted {
            path: "sops.age.enc".to_owned(),
            reason: "the age file cannot be decrypted".to_owned(),
        })
    );
}

#[test]
fn wrapped_data_key_of_the_wrong_length_is_corrupted() {
    let identities = parse_identities(&[identity("age-pq-1")]).unwrap();
    for length in [31, 33] {
        let enc = armor(&age_binary(&recipient("age-pq-1"), &vec![7; length]));
        assert_eq!(
            unwrap(&enc, &identities),
            Err(Error::Corrupted {
                path: "sops.age.enc".to_owned(),
                reason: "the wrapped data key is not 32 bytes".to_owned(),
            })
        );
    }
}
