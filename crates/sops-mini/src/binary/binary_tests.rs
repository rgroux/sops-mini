use super::Binary;
use crate::test_support::{identity, recipient};
use crate::tree::backend::Backend as _;
use crate::tree::operations;
use crate::{Error, Identities, Options, Recipients};

fn encrypt(content: &[u8]) -> Result<String, Error> {
    operations::encrypt::<Binary>(content, &recipients(), &Identities::new(), &Options::new())
}

fn decrypt(file: &str, identities: &Identities) -> Result<Vec<u8>, Error> {
    operations::decrypt::<Binary>(file, identities).map(|content| content.to_vec())
}

/// Bytes that are not UTF-8, with a NUL and a new line.
const CONTENT: &[u8] = b"line1\nbinary \x00\xff\xfe end";

fn recipients() -> Recipients {
    Recipients::new().with_age(recipient("age-classic-1"))
}

fn key() -> Identities {
    Identities::new().with_age(identity("age-classic-1"))
}

#[test]
fn any_bytes_round_trip_in_the_envelope_of_sops() {
    let file = encrypt(CONTENT).unwrap();
    assert!(file.starts_with("{\n\t\"data\": \"ENC[AES256_GCM,data:"));
    assert!(file.contains(",type:str]\",\n\t\"sops\": {\n\t\t\"age\": [\n"));
    // sops writes no rule field in binary files.
    assert!(!file.contains("unencrypted_suffix"));
    assert_eq!(decrypt(&file, &key()).unwrap(), CONTENT);
    assert_eq!(
        Binary::metadata(&file).unwrap().rules.unencrypted_suffix,
        None
    );
}

#[test]
fn empty_content_stays_an_empty_string() {
    let file = encrypt(b"").unwrap();
    assert!(file.starts_with("{\n\t\"data\": \"\",\n"));
    assert_eq!(decrypt(&file, &key()).unwrap(), b"");
}

#[test]
fn reencrypt_and_update_recipients_keep_the_file_readable() {
    let file = encrypt(CONTENT).unwrap();
    let edited = operations::reencrypt::<Binary>(&file, b"new", &key()).unwrap();
    assert_eq!(decrypt(&edited, &key()).unwrap(), b"new");

    let both = recipients().with_age(recipient("age-classic-2"));
    let shared =
        operations::update_recipients::<Binary>(&edited, &key(), &both, &Options::new()).unwrap();
    let second = Identities::new().with_age(identity("age-classic-2"));
    assert_eq!(decrypt(&shared, &second).unwrap(), b"new");
}

#[test]
fn modified_or_unexpected_files_are_refused() {
    let file = encrypt(CONTENT).unwrap();
    let corrupted_path = |result: Result<_, Error>| match result {
        Err(Error::Corrupted { path, .. }) => path,
        other => panic!("{other:?}"),
    };

    // A tag changed in the data.
    let start = file.find(",tag:").unwrap() + 5;
    let mut tampered = file.clone();
    let replacement = if &file[start..=start] == "A" {
        "B"
    } else {
        "A"
    };
    tampered.replace_range(start..=start, replacement);
    assert_eq!(corrupted_path(decrypt(&tampered, &key())), "data");

    // Another field, clear data, no data.
    let extra = file.replacen("{\n\t\"data\"", "{\n\t\"other\": 1,\n\t\"data\"", 1);
    assert_eq!(corrupted_path(decrypt(&extra, &key())), "other");
    let data_end = file.find("\",\n\t\"sops\"").unwrap();
    let clear = format!("{{\n\t\"data\": \"clear{}", &file[data_end..]);
    assert_eq!(corrupted_path(decrypt(&clear, &key())), "data");
    let missing = format!("{{{}", &file[data_end + 3..]);
    assert_eq!(corrupted_path(decrypt(&missing, &key())), "data");

    assert_eq!(
        decrypt("{\"data\": \"x\"}", &key()).map(|_| ()),
        Err(Error::NotSops)
    );
}

#[test]
fn data_of_another_kind_is_refused() {
    let file = encrypt(CONTENT).unwrap();
    let start = file.find("\"data\": ").unwrap() + 8;
    let end = start + file[start..].find(",\n").unwrap();
    let mut number = file.clone();
    number.replace_range(start..end, "5");
    let not_text = Binary::metadata(&number)
        .and_then(|_| decrypt(&number, &key()).map(|_| ()))
        .unwrap_err();
    assert!(
        not_text.to_string().contains("binary data is not a string"),
        "{not_text}"
    );
    let typed = file.replacen(",type:str]", ",type:int]", 1);
    let error = decrypt(&typed, &key()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("binary data must have the type str"),
        "{error}"
    );
}
