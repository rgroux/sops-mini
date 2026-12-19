//! Error type of the crate.
//!
//! Errors describe *where* a problem is (a path in the document, a line, a key position), never the
//! secret value involved: they may end up in logs.

use std::fmt;

use crate::format::Format;

/// Every error returned by `sops-mini`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The document is not valid YAML, JSON or TOML.
    Parse {
        /// Format being parsed.
        format: Format,
        /// 1-based line of the problem, when known.
        line: Option<usize>,
        /// Description of the problem (never contains document values).
        reason: String,
    },
    /// The document has no `sops` metadata section.
    NotSops,
    /// The document to encrypt already has a `sops` metadata section.
    AlreadyEncrypted,
    /// The document uses a feature outside the scope of `sops-mini`.
    Unsupported {
        /// Feature or construct that is not supported.
        what: String,
    },
    /// None of the given identities can open the data key.
    NoMatchingIdentity,
    /// The MAC of the document does not match its content: the file was modified or damaged.
    MacMismatch,
    /// An encrypted value or a metadata field is malformed or cannot be authenticated.
    Corrupted {
        /// Path of the value in the document (`key.subkey`), or name of the metadata field.
        path: String,
        /// What is wrong.
        reason: String,
    },
    /// A key (recipient or identity) is invalid. The key itself is never included.
    InvalidKey {
        /// Which key, for example "age identity #2".
        what: String,
    },
    /// Post-quantum and classic age recipients mixed in one file, without explicit opt-in.
    MixedPostQuantum,
    /// No recipient was given to encrypt the data key.
    NoRecipient,
    /// An encryption rule (`encrypted_regex`, `unencrypted_regex`) cannot be used.
    InvalidRule {
        /// What is wrong.
        reason: String,
    },
    /// Error reported by the Transit server (OpenBao / Vault).
    Vault {
        /// Description of the problem (never contains the token or the data key).
        reason: String,
    },
    /// The operating system random number generator failed.
    Random,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse {
                format,
                line: Some(line),
                reason,
            } => write!(f, "invalid {format} document at line {line}: {reason}"),
            Self::Parse {
                format,
                line: None,
                reason,
            } => write!(f, "invalid {format} document: {reason}"),
            Self::NotSops => f.write_str("not a sops file: the `sops` metadata section is missing"),
            Self::AlreadyEncrypted => {
                f.write_str("the document is already encrypted (it has a `sops` metadata section)")
            }
            Self::Unsupported { what } => write!(f, "unsupported by sops-mini: {what}"),
            Self::NoMatchingIdentity => f.write_str("no identity can decrypt the data key"),
            Self::MacMismatch => f.write_str("MAC mismatch: the file was modified or is damaged"),
            Self::Corrupted { path, reason } => write!(f, "corrupted value at `{path}`: {reason}"),
            Self::InvalidKey { what } => write!(f, "invalid key: {what}"),
            Self::MixedPostQuantum => f.write_str(
                "post-quantum and classic age recipients mixed in one file \
                 (this defeats the post-quantum protection; opt in explicitly to allow it)",
            ),
            Self::NoRecipient => f.write_str("no recipient given for the data key"),
            Self::InvalidRule { reason } => write!(f, "invalid encryption rule: {reason}"),
            Self::Vault { reason } => write!(f, "OpenBao / Vault Transit error: {reason}"),
            Self::Random => f.write_str("the system random number generator failed"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
