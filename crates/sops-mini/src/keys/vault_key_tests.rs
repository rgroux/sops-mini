//! Answers of a Transit server that does not follow the protocol: each one is an error, never a panic.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::thread;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::{unwrap, wrap};
use crate::crypto::data_key::DataKey;
use crate::format::metadata::VaultEntry;
use crate::{Error, VaultKey};

/// Starts a server that answers `200 OK` with `body` to one request; returns its address.
fn answering(body: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap();
            }
        }
        let mut request = vec![0; length];
        reader.read_exact(&mut request).unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();
    });
    address
}

fn vault_reason(result: Result<impl std::fmt::Debug, Error>) -> String {
    match result {
        Err(Error::Vault { reason }) => reason,
        other => panic!("expected a Vault error, got {other:?}"),
    }
}

fn wrap_with(body: &'static [u8]) -> String {
    let key = VaultKey::from_uri(&format!("{}/v1/transit/keys/sops", answering(body))).unwrap();
    vault_reason(wrap(&DataKey::generate().unwrap(), &key, "token"))
}

fn unwrap_with(body: &'static [u8]) -> String {
    let entry = VaultEntry {
        vault_address: answering(body),
        engine_path: "transit".to_owned(),
        key_name: "sops".to_owned(),
        created_at: "2026-01-01T00:00:00Z".to_owned(),
        enc: "vault:v1:x".to_owned(),
    };
    vault_reason(unwrap(&entry, "token"))
}

#[test]
fn encrypt_answer_without_ciphertext() {
    assert_eq!(
        wrap_with(br#"{"data":{}}"#),
        "no ciphertext in the encrypt response"
    );
}

#[test]
fn decrypt_answers_that_are_not_a_data_key() {
    assert_eq!(
        unwrap_with(br#"{"data":{}}"#),
        "no plaintext in the decrypt response"
    );
    assert_eq!(
        unwrap_with(br#"{"data":{"plaintext":"not base64!"}}"#),
        "the decrypted data key is not base64"
    );
    let short = format!(
        r#"{{"data":{{"plaintext":"{}"}}}}"#,
        STANDARD.encode([7; 31])
    );
    assert_eq!(
        unwrap_with(short.leak().as_bytes()),
        "the decrypted data key is not 32 bytes"
    );
}

#[test]
fn answers_that_are_not_json() {
    assert_eq!(unwrap_with(b"<html>"), "the response is not JSON");
    assert_eq!(unwrap_with(b"\xff\xfe"), "unreadable response");
}
