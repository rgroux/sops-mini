//! Numbers that sops reads in YAML and `yaml_serde` takes for strings: octal numbers with a leading
//! zero (`0644`), underscores (`1_000`), upper-case prefixes (`0X1F`).
//!
//! sops uses Go `yaml.v3`: the underscores of a plain scalar are removed, then it is read by
//! `strconv.ParseInt` with the base of its prefix, else as a decimal float (`0864` is the float 864).

use crate::format::value_type::ClearValue;

/// The number of a plain scalar; `None` if it is not a number, or an integer above 64 signed bits,
/// which sops refuses.
pub(crate) fn read(token: &str) -> Option<ClearValue> {
    // As in Go, only a digit or a sign starts a number with these rules.
    if !token.starts_with(|first: char| first.is_ascii_digit() || matches!(first, '+' | '-')) {
        return None;
    }
    let plain = token.replace('_', "");
    let (negative, digits) = match plain.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, plain.strip_prefix('+').unwrap_or(&plain)),
    };
    if let Some(magnitude) = integer(digits) {
        let value = if negative {
            -i128::from(magnitude)
        } else {
            i128::from(magnitude)
        };
        if let Ok(value) = i64::try_from(value) {
            return Some(ClearValue::Int(i128::from(value)));
        }
        if !negative {
            return None;
        }
    }
    if !is_decimal_float(digits) {
        return None;
    }
    let value: f64 = plain.parse().ok()?;
    value.is_finite().then_some(ClearValue::Float(value))
}

/// Digits in the base of their prefix: `0x`, `0o`, `0b`, a leading `0` (octal), else decimal.
fn integer(digits: &str) -> Option<u64> {
    let (radix, digits) = match digits.as_bytes() {
        [b'0', b'x' | b'X', _, ..] => (16, &digits[2..]),
        [b'0', b'o' | b'O', _, ..] => (8, &digits[2..]),
        [b'0', b'b' | b'B', _, ..] => (2, &digits[2..]),
        [b'0', _, ..] => (8, &digits[1..]),
        _ => (10, digits),
    };
    // `from_str_radix` would accept a second sign.
    if digits.starts_with(['+', '-']) {
        return None;
    }
    u64::from_str_radix(digits, radix).ok()
}

/// `[0-9]+(\.[0-9]*)?` or `\.[0-9]+`, then an optional exponent.
fn is_decimal_float(text: &str) -> bool {
    let all_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (text, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let exponent = exponent.map(|text| text.strip_prefix(['+', '-']).unwrap_or(text));
    !(whole.is_empty() && fraction.is_empty())
        && all_digits(whole)
        && all_digits(fraction)
        && exponent.is_none_or(|digits| !digits.is_empty() && all_digits(digits))
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;
