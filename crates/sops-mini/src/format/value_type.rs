//! Clear values and their text form before encryption.
//!
//! sops encrypts the *text* of a value and records its type in `type:`. The text must match sops byte for
//! byte: it is also the input of the MAC. sops is written in Go, so the rules below follow Go's
//! `strconv` functions (`FormatInt`, `FormatFloat(f, 'f', -1, 64)` and their parsers); booleans are
//! `True` / `False`.

use std::fmt;

use zeroize::{Zeroize, Zeroizing};

/// Type tag of an encrypted value (`type:` field).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueType {
    Str,
    Int,
    Float,
    Bool,
    Comment,
    /// YAML date or time.
    Time,
    /// TOML date or time: a sops-mini extension (TOML files are not read by sops).
    Datetime,
}

impl ValueType {
    /// Name written in the `type:` field.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Str => "str",
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Comment => "comment",
            Self::Time => "time",
            Self::Datetime => "datetime",
        }
    }

    /// Parses the `type:` field.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "str" => Some(Self::Str),
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "bool" => Some(Self::Bool),
            "comment" => Some(Self::Comment),
            "time" => Some(Self::Time),
            "datetime" => Some(Self::Datetime),
            _ => None,
        }
    }
}

/// A clear scalar value. Strings are zeroized on drop.
#[derive(Clone, PartialEq)]
pub(crate) enum ClearValue {
    /// A string; also used for decrypted comments.
    Str(String),
    /// An integer; `i128` holds every signed and unsigned 64-bit YAML integer.
    Int(i128),
    Float(f64),
    Bool(bool),
    /// YAML date or time, as sops writes it (RFC 3339).
    Time(String),
    /// TOML date or time, as its TOML text (sops-mini extension).
    Datetime(String),
}

impl ClearValue {
    /// Type tag written for this value.
    pub(crate) fn value_type(&self) -> ValueType {
        match self {
            Self::Str(_) => ValueType::Str,
            Self::Int(_) => ValueType::Int,
            Self::Float(_) => ValueType::Float,
            Self::Bool(_) => ValueType::Bool,
            Self::Time(_) => ValueType::Time,
            Self::Datetime(_) => ValueType::Datetime,
        }
    }

    /// Text encrypted by sops for this value, also hashed into the MAC.
    pub(crate) fn to_plaintext(&self) -> Zeroizing<Vec<u8>> {
        let text = match self {
            Self::Str(text) | Self::Time(text) | Self::Datetime(text) => text.clone(),
            Self::Int(number) => number.to_string(),
            Self::Float(number) => format_float(*number),
            // sops writes booleans capitalized (inherited from its first, Python, version), both in
            // the encrypted text and in the MAC input.
            Self::Bool(flag) => if *flag { "True" } else { "False" }.to_owned(),
        };
        Zeroizing::new(text.into_bytes())
    }

    /// Rebuilds a value from its decrypted text and type tag.
    ///
    /// # Errors
    /// A static description when the text is not valid for the type (never the text itself).
    pub(crate) fn from_plaintext(
        value_type: ValueType,
        plaintext: &[u8],
    ) -> Result<Self, &'static str> {
        let text = std::str::from_utf8(plaintext).map_err(|_| "decrypted text is not UTF-8")?;
        match value_type {
            ValueType::Str | ValueType::Comment => Ok(Self::Str(text.to_owned())),
            ValueType::Int => text
                .parse()
                .map(Self::Int)
                .map_err(|_| "decrypted text is not an integer"),
            ValueType::Float => parse_go_float(text)
                .map(Self::Float)
                .ok_or("decrypted text is not a float"),
            ValueType::Bool => parse_go_bool(text)
                .map(Self::Bool)
                .ok_or("decrypted text is not a boolean"),
            ValueType::Time => Ok(Self::Time(text.to_owned())),
            ValueType::Datetime => Ok(Self::Datetime(text.to_owned())),
        }
    }
}

impl Drop for ClearValue {
    fn drop(&mut self) {
        if let Self::Str(text) | Self::Time(text) | Self::Datetime(text) = self {
            text.zeroize();
        }
    }
}

/// Never prints the value itself.
impl fmt::Debug for ClearValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClearValue::{}(<redacted>)", self.value_type().name())
    }
}

/// Formats a float like Go `strconv.FormatFloat(f, 'f', -1, 64)`: shortest text that reads back to the
/// same number, never with an exponent (`1e10` gives `10000000000`, `1.0` gives `1`).
///
/// Rust's `Display` for `f64` follows the same rules for finite numbers; only the special values are
/// spelled differently in Go.
pub(crate) fn format_float(number: f64) -> String {
    if number.is_nan() {
        "NaN".to_owned()
    } else if number.is_infinite() {
        if number > 0.0 { "+Inf" } else { "-Inf" }.to_owned()
    } else {
        number.to_string()
    }
}

/// Parses a float like Go `strconv.ParseFloat`, which also reads `Inf`, `+Inf` and `NaN`.
fn parse_go_float(text: &str) -> Option<f64> {
    // Rust accepts the same special values, case-insensitive, with an optional sign.
    text.parse().ok()
}

/// Parses a boolean like Go `strconv.ParseBool`.
fn parse_go_bool(text: &str) -> Option<bool> {
    match text {
        "1" | "t" | "T" | "true" | "TRUE" | "True" => Some(true),
        "0" | "f" | "F" | "false" | "FALSE" | "False" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
#[path = "value_type_tests.rs"]
mod tests;
