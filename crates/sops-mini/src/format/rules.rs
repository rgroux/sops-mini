//! Encryption rules: which values of a file are encrypted and which enter the MAC, as sops decides it.
//!
//! A file has at most one rule, written in its metadata: `unencrypted_suffix` (the default of sops,
//! `_unencrypted`), `encrypted_regex` or `unencrypted_regex`. Each rule is tested on every key of the
//! path of a value, so that it covers a whole subtree. The regular expressions are searched anywhere in
//! the key (like Go `regexp.MatchString`): anchor them with `^…$` to match whole keys.

use regex::Regex;

use crate::{Error, Options};

/// Suffix used by sops when a file declares no rule.
pub(crate) const DEFAULT_UNENCRYPTED_SUFFIX: &str = "_unencrypted";

/// A regular expression of a rule, with its text as written in the metadata.
#[derive(Debug, Clone)]
pub(crate) struct KeyRegex {
    pattern: String,
    regex: Regex,
}

impl KeyRegex {
    /// Compiles a rule pattern. The error names the rule, not the pattern.
    pub(crate) fn new(pattern: &str, rule: &str) -> Result<Self, String> {
        let regex = Regex::new(pattern)
            .map_err(|_| format!("`{rule}` is not a valid regular expression"))?;
        Ok(Self {
            pattern: pattern.to_owned(),
            regex,
        })
    }

    /// The pattern, as written in the metadata.
    pub(crate) fn pattern(&self) -> &str {
        &self.pattern
    }

    fn matches_any(&self, path: &[String]) -> bool {
        path.iter().any(|key| self.regex.is_match(key))
    }
}

/// Two rules are the same when their patterns are.
impl PartialEq for KeyRegex {
    fn eq(&self, other: &Self) -> bool {
        self.pattern == other.pattern
    }
}

impl Eq for KeyRegex {}

/// The encryption rules of a file, as written in its metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EncryptionRules {
    /// `None` when the field is absent, as in the binary files of sops: without another rule, values
    /// are then read with the default suffix; the field is not written back.
    pub(crate) unencrypted_suffix: Option<String>,
    /// Only the values with a key of their path matching are encrypted.
    pub(crate) encrypted_regex: Option<KeyRegex>,
    /// The values with a key of their path matching stay clear.
    pub(crate) unencrypted_regex: Option<KeyRegex>,
    /// Only the encrypted values enter the MAC.
    pub(crate) mac_only_encrypted: bool,
}

impl EncryptionRules {
    /// Rules of a new document without options: the default suffix of sops, every value in the MAC.
    pub(crate) fn new_file() -> Self {
        Self {
            unencrypted_suffix: Some(DEFAULT_UNENCRYPTED_SUFFIX.to_owned()),
            ..Self::none()
        }
    }

    /// No rule field (as read from a file before its fields are known).
    pub(crate) fn none() -> Self {
        Self {
            unencrypted_suffix: None,
            encrypted_regex: None,
            unencrypted_regex: None,
            mac_only_encrypted: false,
        }
    }

    /// Rules of a new document: the rule of `options`, else the default suffix of sops.
    pub(crate) fn for_new_file(options: &Options) -> Result<Self, Error> {
        let invalid = |reason: String| Error::InvalidRule { reason };
        let mut rules = Self::none();
        if let Some(pattern) = options.encrypted_regex() {
            rules.encrypted_regex =
                Some(KeyRegex::new(pattern, "encrypted_regex").map_err(invalid)?);
        } else if let Some(pattern) = options.unencrypted_regex() {
            rules.unencrypted_regex =
                Some(KeyRegex::new(pattern, "unencrypted_regex").map_err(invalid)?);
        } else {
            rules = Self::new_file();
        }
        Ok(rules)
    }

    /// Rules of a new binary file: sops writes no rule field for these.
    #[cfg(feature = "json")]
    pub(crate) fn binary() -> Self {
        Self::none()
    }

    /// Refuses more than one rule in a file, as sops does.
    pub(crate) fn check(&self) -> Result<(), String> {
        let count = usize::from(self.unencrypted_suffix.is_some())
            + usize::from(self.encrypted_regex.is_some())
            + usize::from(self.unencrypted_regex.is_some());
        if count > 1 {
            return Err(
                "more than one of unencrypted_suffix, encrypted_regex and unencrypted_regex"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Whether the value at `path` is encrypted, by the rules of sops.
    pub(crate) fn is_encrypted(&self, path: &[String]) -> bool {
        if let Some(regex) = &self.encrypted_regex {
            return regex.matches_any(path);
        }
        if let Some(regex) = &self.unencrypted_regex {
            return !regex.matches_any(path);
        }
        // Without any rule field, files read like the default of sops.
        let suffix = self
            .unencrypted_suffix
            .as_deref()
            .unwrap_or(DEFAULT_UNENCRYPTED_SUFFIX);
        suffix.is_empty() || !path.iter().any(|key| key.ends_with(suffix))
    }

    /// Whether a value enters the MAC.
    pub(crate) fn in_mac(&self, encrypted: bool) -> bool {
        !self.mac_only_encrypted || encrypted
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
