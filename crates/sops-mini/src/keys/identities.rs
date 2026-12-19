//! Identities: the secrets that can open a data key. Zeroized on drop, never printed.

use std::fmt;

use zeroize::{Zeroize, ZeroizeOnDrop};

/// The secrets available to open the data key of a file.
///
/// ```
/// use sops_mini::Identities;
///
/// let identities = Identities::new().with_age("AGE-SECRET-KEY-1…");
/// // Debug output never shows a key.
/// assert!(!format!("{identities:?}").contains("AGE-SECRET-KEY"));
/// ```
#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub struct Identities {
    age: Vec<String>,
    vault_token: Option<String>,
}

impl Identities {
    /// No identity.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an age identity: `AGE-SECRET-KEY-1…` (classic) or `AGE-SECRET-KEY-PQ-1…` (post-quantum).
    #[must_use]
    pub fn with_age(mut self, identity: impl Into<String>) -> Self {
        self.age.push(identity.into());
        self
    }

    /// Sets the OpenBao / Vault token, used to open (and create) Transit-wrapped data keys.
    #[must_use]
    pub fn with_vault_token(mut self, token: impl Into<String>) -> Self {
        self.vault_token = Some(token.into());
        self
    }

    /// age identities, in the order they were added.
    pub(crate) fn age(&self) -> &[String] {
        &self.age
    }

    /// Vault token, if any.
    pub(crate) fn vault_token(&self) -> Option<&str> {
        self.vault_token.as_deref()
    }
}

/// Shows how many keys are present, never the keys.
impl fmt::Debug for Identities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identities")
            .field("age", &format_args!("<{} redacted>", self.age.len()))
            .field(
                "vault_token",
                &format_args!(
                    "{}",
                    if self.vault_token.is_some() {
                        "<redacted>"
                    } else {
                        "None"
                    }
                ),
            )
            .finish()
    }
}

#[cfg(test)]
#[path = "identities_tests.rs"]
mod tests;
