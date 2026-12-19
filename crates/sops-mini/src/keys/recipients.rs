//! Recipients: where the data key of a file is wrapped. They hold no secret.

use crate::Error;

/// An OpenBao / Vault Transit key (`sops.hc_vault` entry).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VaultKey {
    address: String,
    engine_path: String,
    key_name: String,
}

impl VaultKey {
    /// Creates a Vault Transit key reference, for example
    /// `VaultKey::new("https://vault.example.org:8200", "transit", "sops")`.
    #[must_use]
    pub fn new(
        address: impl Into<String>,
        engine_path: impl Into<String>,
        key_name: impl Into<String>,
    ) -> Self {
        Self {
            address: address.into(),
            engine_path: engine_path.into(),
            key_name: key_name.into(),
        }
    }

    /// Parses a Transit key URI as given to `sops --hc-vault-transit`:
    /// `https://vault.example.org:8200/v1/<engine path>/keys/<key name>`.
    ///
    /// ```
    /// use sops_mini::VaultKey;
    ///
    /// let key = VaultKey::from_uri("https://vault.example.org:8200/v1/sops/transit/keys/salt").unwrap();
    /// assert_eq!(key.address(), "https://vault.example.org:8200");
    /// assert_eq!(key.engine_path(), "sops/transit");
    /// assert_eq!(key.key_name(), "salt");
    /// ```
    ///
    /// # Errors
    /// [`Error::InvalidKey`] if the URI does not have this shape.
    pub fn from_uri(uri: &str) -> Result<Self, Error> {
        let invalid = || Error::InvalidKey {
            what: "Vault Transit URI (expected `https://host:port/v1/<engine>/keys/<key>`)"
                .to_owned(),
        };
        let uri = uri.trim();
        let after_scheme = uri
            .strip_prefix("https://")
            .or_else(|| uri.strip_prefix("http://"))
            .ok_or_else(invalid)?;
        let host_end = after_scheme.find('/').ok_or_else(invalid)?;
        let address = &uri[..uri.len() - after_scheme.len() + host_end];
        let path = after_scheme[host_end..]
            .strip_prefix("/v1/")
            .ok_or_else(invalid)?;
        let (engine_path, key_name) = path.rsplit_once("/keys/").ok_or_else(invalid)?;
        if engine_path.is_empty() || key_name.is_empty() || key_name.contains('/') {
            return Err(invalid());
        }
        Ok(Self::new(address, engine_path, key_name))
    }

    /// Vault server address (`vault_address`).
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Mount path of the Transit secrets engine (`engine_path`).
    #[must_use]
    pub fn engine_path(&self) -> &str {
        &self.engine_path
    }

    /// Name of the Transit key (`key_name`).
    #[must_use]
    pub fn key_name(&self) -> &str {
        &self.key_name
    }
}

/// The recipients of a file: every one of them can open the data key.
///
/// ```
/// use sops_mini::Recipients;
///
/// let recipients = Recipients::new()
///     .with_age("age1z9kzel7wesu8f8g9cq5zltyu2tg8k4kuh9clwne9slmsvf2v9qlqz992uw");
/// assert_eq!(recipients.age().len(), 1);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recipients {
    age: Vec<String>,
    vault: Vec<VaultKey>,
}

impl Recipients {
    /// No recipient.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an age recipient: `age1…` (classic) or `age1pq1…` (post-quantum).
    #[must_use]
    pub fn with_age(mut self, recipient: impl Into<String>) -> Self {
        self.age.push(recipient.into());
        self
    }

    /// Adds an OpenBao / Vault Transit key.
    #[must_use]
    pub fn with_vault(mut self, key: VaultKey) -> Self {
        self.vault.push(key);
        self
    }

    /// Removes an age recipient (every occurrence); nothing happens if it is not there.
    #[must_use]
    pub fn without_age(mut self, recipient: &str) -> Self {
        self.age.retain(|age| age != recipient);
        self
    }

    /// Removes an OpenBao / Vault Transit key (every occurrence); nothing happens if it is not there.
    #[must_use]
    pub fn without_vault(mut self, key: &VaultKey) -> Self {
        self.vault.retain(|vault| vault != key);
        self
    }

    /// age recipients, in the order they were added.
    #[must_use]
    pub fn age(&self) -> &[String] {
        &self.age
    }

    /// Vault Transit keys, in the order they were added.
    #[must_use]
    pub fn vault(&self) -> &[VaultKey] {
        &self.vault
    }

    /// True when there is no recipient at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.age.is_empty() && self.vault.is_empty()
    }
}

#[cfg(test)]
#[path = "recipients_tests.rs"]
mod tests;
