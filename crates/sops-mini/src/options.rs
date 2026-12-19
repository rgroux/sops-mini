//! Options of write operations.

/// Options for operations that write a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    allow_mixed_pq: bool,
    rule: Option<NewFileRule>,
}

/// The encryption rule of a new document, other than the default `_unencrypted` suffix.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NewFileRule {
    EncryptedRegex(String),
    UnencryptedRegex(String),
}

impl Options {
    /// Default options: mixing post-quantum and classic age recipients is refused, new documents use
    /// the `_unencrypted` suffix rule of sops.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Allows a file to have both post-quantum (`age1pq1…`) and classic (`age1…`) age recipients.
    ///
    /// Off by default: anyone holding a classic identity can open such a file, so a future quantum
    /// computer could too, which defeats the post-quantum recipients.
    #[must_use]
    pub fn with_allow_mixed_pq(mut self, allow: bool) -> Self {
        self.allow_mixed_pq = allow;
        self
    }

    /// Whether mixed post-quantum and classic age recipients are allowed.
    #[must_use]
    pub fn allow_mixed_pq(&self) -> bool {
        self.allow_mixed_pq
    }

    /// New documents encrypt **only** the values with a key of their path matching `pattern` (sops
    /// `encrypted_regex`); every other value stays clear. Replaces any other rule.
    ///
    /// The pattern uses the RE2 syntax of sops and is searched anywhere in each key: anchor it
    /// (`^(password|token)$`) to match whole keys. A key that does not match leaves its value **clear,
    /// without any error**: check the result. Applies to `encrypt` (YAML, JSON, TOML); existing files
    /// keep their own rule, and binary files have none.
    #[must_use]
    pub fn with_encrypted_regex(mut self, pattern: impl Into<String>) -> Self {
        self.rule = Some(NewFileRule::EncryptedRegex(pattern.into()));
        self
    }

    /// New documents leave **clear** the values with a key of their path matching `pattern` (sops
    /// `unencrypted_regex`); every other value is encrypted. Replaces any other rule.
    ///
    /// Same syntax and scope as [`Options::with_encrypted_regex`].
    #[must_use]
    pub fn with_unencrypted_regex(mut self, pattern: impl Into<String>) -> Self {
        self.rule = Some(NewFileRule::UnencryptedRegex(pattern.into()));
        self
    }

    /// The `encrypted_regex` rule for new documents, if any.
    #[must_use]
    pub fn encrypted_regex(&self) -> Option<&str> {
        match &self.rule {
            Some(NewFileRule::EncryptedRegex(pattern)) => Some(pattern),
            _ => None,
        }
    }

    /// The `unencrypted_regex` rule for new documents, if any.
    #[must_use]
    pub fn unencrypted_regex(&self) -> Option<&str> {
        match &self.rule {
            Some(NewFileRule::UnencryptedRegex(pattern)) => Some(pattern),
            _ => None,
        }
    }
}
