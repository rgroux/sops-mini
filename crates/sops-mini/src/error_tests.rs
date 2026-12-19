use super::Error;
use crate::format::Format;

#[test]
fn parse_error_shows_line_when_known() {
    let error = Error::Parse {
        format: Format::Yaml,
        line: Some(3),
        reason: "bad indentation".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "invalid YAML document at line 3: bad indentation"
    );
}

#[test]
fn corrupted_error_names_the_path() {
    let error = Error::Corrupted {
        path: "ldap.bind_password".to_owned(),
        reason: "authentication failed".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "corrupted value at `ldap.bind_password`: authentication failed"
    );
}

#[test]
fn error_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync + std::error::Error>() {}
    assert_send_sync::<Error>();
}

#[test]
fn every_variant_has_a_message_without_values() {
    let cases = [
        (
            Error::Parse {
                format: Format::Toml,
                line: None,
                reason: "syntax error".to_owned(),
            },
            "invalid TOML document: syntax error",
        ),
        (
            Error::NotSops,
            "not a sops file: the `sops` metadata section is missing",
        ),
        (
            Error::AlreadyEncrypted,
            "the document is already encrypted (it has a `sops` metadata section)",
        ),
        (
            Error::Unsupported {
                what: "JSON format".to_owned(),
            },
            "unsupported by sops-mini: JSON format",
        ),
        (
            Error::NoMatchingIdentity,
            "no identity can decrypt the data key",
        ),
        (
            Error::MacMismatch,
            "MAC mismatch: the file was modified or is damaged",
        ),
        (
            Error::InvalidKey {
                what: "age identity #2".to_owned(),
            },
            "invalid key: age identity #2",
        ),
        (Error::NoRecipient, "no recipient given for the data key"),
        (
            Error::Vault {
                reason: "permission denied".to_owned(),
            },
            "OpenBao / Vault Transit error: permission denied",
        ),
        (Error::Random, "the system random number generator failed"),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
    assert!(
        Error::MixedPostQuantum
            .to_string()
            .starts_with("post-quantum and classic age recipients mixed in one file")
    );
}
