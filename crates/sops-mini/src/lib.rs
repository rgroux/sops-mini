//! SOPS-compatible encryption of YAML, JSON and binary files with age (classic and post-quantum) and
//! OpenBao / Vault Transit keys.
//!
//! `sops-mini` covers a deliberately reduced part of [SOPS](https://github.com/getsops/sops): YAML,
//! JSON and binary files, `AES256_GCM`, age and OpenBao / Vault Transit keys. Within that scope, files
//! are compatible with `sops` in both directions. TOML files are a sops-mini extension (feature `toml`,
//! not readable by `sops`). Everything else is refused with [`Error::Unsupported`].
//!
//! ```no_run
//! use sops_mini::{Format, Identities, decrypt};
//!
//! let encrypted = std::fs::read_to_string("secrets.yaml")?;
//! let identities = Identities::new().with_age(std::env::var("AGE_KEY")?);
//! let clear = decrypt(&encrypted, Format::Yaml, &identities)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The `sops-mini-cli` crate provides the `sops-mini` command, which replaces `sops` for this scope.

#![cfg_attr(docsrs, feature(doc_cfg))]

mod api;
#[cfg(feature = "json")]
mod binary;
mod crypto;
mod error;
mod format;
#[cfg(feature = "json")]
mod json;
mod keys;
mod options;
#[cfg(test)]
mod test_support;
#[cfg(feature = "toml")]
mod toml;
mod tree;
mod yaml;

pub use api::{decrypt, encrypt, recipients, reencrypt, rotate, update_recipients};
#[cfg(feature = "json")]
pub use api::{decrypt_binary, encrypt_binary, reencrypt_binary};
pub use error::Error;
pub use format::{Format, detect_format};
pub use keys::{Identities, Recipients, VaultKey};
pub use options::Options;
