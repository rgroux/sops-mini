//! The `sops` metadata section, whatever the file format: its fields, how they are read, and the list of
//! fields to write, in the order of sops. Each format turns that list into its own syntax
//! (`yaml/metadata.rs`, `toml/metadata.rs`, `json/metadata.rs`).
//!
//! Anything that would change how values are protected and that sops-mini does not implement (other key
//! services, `encrypted_suffix` and comment rules, unknown fields) is refused rather than ignored.

use yaml_serde::{Mapping, Value};

use crate::Error;
use crate::format::rules::{EncryptionRules, KeyRegex};

/// Value written in `sops.version`: the sops release whose file format sops-mini reproduces (checked
/// against the reference files).
pub(crate) const SOPS_FORMAT_VERSION: &str = "3.13.3";

/// One `sops.age` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgeEntry {
    pub(crate) recipient: String,
    /// The data key, as an ASCII-armored age file.
    pub(crate) enc: String,
}

/// One `sops.hc_vault` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VaultEntry {
    pub(crate) vault_address: String,
    pub(crate) engine_path: String,
    pub(crate) key_name: String,
    pub(crate) created_at: String,
    /// The data key, wrapped by Vault Transit (`vault:v1:…`).
    pub(crate) enc: String,
}

/// Parsed `sops` metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) age: Vec<AgeEntry>,
    pub(crate) hc_vault: Vec<VaultEntry>,
    /// Text of `lastmodified`, used verbatim as the MAC additional data.
    pub(crate) lastmodified: String,
    /// Encrypted MAC (`ENC[…]`).
    pub(crate) mac: String,
    pub(crate) rules: EncryptionRules,
    pub(crate) version: String,
}

impl Metadata {
    /// Reads the metadata from the value of the `sops` key (TOML and JSON values are converted first).
    pub(crate) fn from_value(sops: &Value) -> Result<Self, Error> {
        let Value::Mapping(sops) = sops else {
            return Err(invalid("`sops` is not a map"));
        };

        let mut metadata = Self {
            age: Vec::new(),
            hc_vault: Vec::new(),
            lastmodified: String::new(),
            mac: String::new(),
            // Fields absent from the file: no rule written, every value in the MAC.
            rules: EncryptionRules::none(),
            version: String::new(),
        };
        let (mut lastmodified, mut mac) = (None, None);
        for (key, value) in sops {
            let name = key.as_str().ok_or_else(|| invalid("non-text key"))?;
            match name {
                "age" => metadata.age = age_entries(value)?,
                "hc_vault" => metadata.hc_vault = vault_entries(value)?,
                "lastmodified" => lastmodified = Some(text(value, "lastmodified")?),
                "mac" => mac = Some(text(value, "mac")?),
                "unencrypted_suffix" => {
                    metadata.rules.unencrypted_suffix = Some(text(value, "unencrypted_suffix")?);
                }
                "encrypted_regex" => {
                    let pattern = text(value, name)?;
                    metadata.rules.encrypted_regex =
                        Some(KeyRegex::new(&pattern, name).map_err(|reason| invalid(&reason))?);
                }
                "unencrypted_regex" => {
                    let pattern = text(value, name)?;
                    metadata.rules.unencrypted_regex =
                        Some(KeyRegex::new(&pattern, name).map_err(|reason| invalid(&reason))?);
                }
                "mac_only_encrypted" => {
                    metadata.rules.mac_only_encrypted = value
                        .as_bool()
                        .ok_or_else(|| invalid("`mac_only_encrypted` is not a boolean"))?;
                }
                "version" => metadata.version = text(value, "version")?,
                // Other key services: accepted only when empty (older sops versions write `kms: []`).
                "kms" | "gcp_kms" | "azure_kv" | "pgp" => {
                    if !is_empty(value) {
                        return Err(unsupported(&format!("`{name}` keys")));
                    }
                }
                "key_groups" | "shamir_threshold" => {
                    return Err(unsupported("Shamir key groups"));
                }
                "encrypted_suffix" | "encrypted_comment_regex" | "unencrypted_comment_regex" => {
                    return Err(unsupported(&format!("partial encryption rule `{name}`")));
                }
                other => return Err(unsupported(&format!("metadata field `{other}`"))),
            }
        }
        metadata.rules.check().map_err(|reason| invalid(&reason))?;
        metadata.lastmodified = lastmodified.ok_or_else(|| invalid("`lastmodified` is missing"))?;
        metadata.mac = mac.ok_or_else(|| invalid("`mac` is missing"))?;
        Ok(metadata)
    }

    /// The fields to write, in the order of sops (alphabetical). Absent rules, a false
    /// `mac_only_encrypted` and empty key lists are left out, as sops does.
    pub(crate) fn fields(&self) -> Vec<(&'static str, Field<'_>)> {
        let mut fields = vec![
            ("lastmodified", Field::Text(&self.lastmodified)),
            ("mac", Field::Text(&self.mac)),
            ("version", Field::Text(&self.version)),
        ];
        if !self.age.is_empty() {
            let entries = self.age.iter().map(|entry| {
                vec![
                    ("enc", entry.enc.as_str()),
                    ("recipient", entry.recipient.as_str()),
                ]
            });
            fields.push(("age", Field::Entries(entries.collect())));
        }
        if !self.hc_vault.is_empty() {
            let entries = self.hc_vault.iter().map(|entry| {
                vec![
                    ("created_at", entry.created_at.as_str()),
                    ("enc", entry.enc.as_str()),
                    ("engine_path", entry.engine_path.as_str()),
                    ("key_name", entry.key_name.as_str()),
                    ("vault_address", entry.vault_address.as_str()),
                ]
            });
            fields.push(("hc_vault", Field::Entries(entries.collect())));
        }
        let rules = &self.rules;
        if let Some(regex) = &rules.encrypted_regex {
            fields.push(("encrypted_regex", Field::Text(regex.pattern())));
        }
        if let Some(regex) = &rules.unencrypted_regex {
            fields.push(("unencrypted_regex", Field::Text(regex.pattern())));
        }
        if let Some(suffix) = &rules.unencrypted_suffix {
            fields.push(("unencrypted_suffix", Field::Text(suffix)));
        }
        if rules.mac_only_encrypted {
            fields.push(("mac_only_encrypted", Field::True));
        }
        fields.sort_by_key(|(name, _)| *name);
        fields
    }
}

/// A field of the `sops` section, as [`Metadata::fields`] lists it.
pub(crate) enum Field<'a> {
    Text(&'a str),
    /// A boolean that is only written when true (`mac_only_encrypted`).
    True,
    /// The entries of a key service, each as `(name, text)` fields in the order of sops.
    Entries(Vec<Vec<(&'static str, &'a str)>>),
}

fn age_entries(value: &Value) -> Result<Vec<AgeEntry>, Error> {
    entries(value, "age")?
        .iter()
        .map(|entry| {
            Ok(AgeEntry {
                recipient: field(entry, "age", "recipient")?,
                enc: field(entry, "age", "enc")?,
            })
        })
        .collect()
}

fn vault_entries(value: &Value) -> Result<Vec<VaultEntry>, Error> {
    entries(value, "hc_vault")?
        .iter()
        .map(|entry| {
            Ok(VaultEntry {
                vault_address: field(entry, "hc_vault", "vault_address")?,
                engine_path: field(entry, "hc_vault", "engine_path")?,
                key_name: field(entry, "hc_vault", "key_name")?,
                created_at: field(entry, "hc_vault", "created_at")?,
                enc: field(entry, "hc_vault", "enc")?,
            })
        })
        .collect()
}

/// A list of maps (an absent value or null counts as empty).
fn entries<'a>(value: &'a Value, name: &str) -> Result<Vec<&'a Mapping>, Error> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::Sequence(items) => items
            .iter()
            .map(|item| {
                item.as_mapping()
                    .ok_or_else(|| invalid(&format!("`{name}` entry is not a map")))
            })
            .collect(),
        _ => Err(invalid(&format!("`{name}` is not a list"))),
    }
}

fn field(entry: &Mapping, list: &str, name: &str) -> Result<String, Error> {
    let value = entry
        .get(name)
        .ok_or_else(|| invalid(&format!("`{list}` entry without `{name}`")))?;
    text(value, name)
}

/// Text of a scalar field; numbers are accepted for `version` written unquoted by old sops versions.
fn text(value: &Value, name: &str) -> Result<String, Error> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        _ => Err(invalid(&format!("`{name}` is not text"))),
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Sequence(items) => items.is_empty(),
        Value::Mapping(map) => map.is_empty(),
        _ => false,
    }
}

fn invalid(reason: &str) -> Error {
    Error::Corrupted {
        path: "sops".to_owned(),
        reason: reason.to_owned(),
    }
}

fn unsupported(what: &str) -> Error {
    Error::Unsupported {
        what: what.to_owned(),
    }
}
