//! Fake OpenBao / Vault Transit server for the tests, same scheme as
//! `tests/sops_reference/vault_mock.py`: NO cryptography, the "ciphertext" is the base64 of
//! `<key name>:<plaintext>`. It checks the request shape, the token and the key name.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::thread;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// Token accepted by the fake server (the one used to generate the reference files).
pub(crate) const TOKEN: &str = "reference-token";

/// Address written in the reference files generated with the fake server.
pub(crate) const REFERENCE_ADDRESS: &str = "http://127.0.0.1:8299";

/// Starts a fake server on a free local port; returns its address (`http://127.0.0.1:<port>`).
pub(crate) fn start() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // A broken connection only fails the request that used it.
            let _ = handle(stream);
        }
    });
    address
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let (mut length, mut token) = (0, String::new());
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "x-vault-token" => value.trim().clone_into(&mut token),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (status, reply) = respond(&path, &token, &body);
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    )
}

fn respond(path: &str, token: &str, body: &[u8]) -> (&'static str, String) {
    if token != TOKEN {
        return (
            "403 Forbidden",
            r#"{"errors":["permission denied"]}"#.to_owned(),
        );
    }
    // JSON is YAML: the request is read with yaml_serde.
    let request: yaml_serde::Value = yaml_serde::from_slice(body).unwrap_or_default();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let (action, key) = match parts.as_slice() {
        ["v1", .., action, key] => (*action, *key),
        _ => return ("404 Not Found", r#"{"errors":[]}"#.to_owned()),
    };
    match (
        action,
        request["plaintext"].as_str(),
        request["ciphertext"].as_str(),
    ) {
        ("encrypt", Some(plaintext), _) => {
            let ciphertext = format!("vault:v1:{}", STANDARD.encode(format!("{key}:{plaintext}")));
            (
                "200 OK",
                format!(r#"{{"data":{{"ciphertext":"{ciphertext}"}}}}"#),
            )
        }
        ("decrypt", _, Some(ciphertext)) => {
            let decoded = ciphertext
                .strip_prefix("vault:v1:")
                .and_then(|encoded| STANDARD.decode(encoded).ok())
                .and_then(|bytes| String::from_utf8(bytes).ok());
            match decoded.as_deref().and_then(|text| text.split_once(':')) {
                Some((owner, plaintext)) if owner == key => (
                    "200 OK",
                    format!(r#"{{"data":{{"plaintext":"{plaintext}"}}}}"#),
                ),
                _ => (
                    "400 Bad Request",
                    r#"{"errors":["cipher: message authentication failed"]}"#.to_owned(),
                ),
            }
        }
        _ => (
            "400 Bad Request",
            r#"{"errors":["bad request"]}"#.to_owned(),
        ),
    }
}
