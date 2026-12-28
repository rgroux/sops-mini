//! Dates and times that sops reads in YAML: `yaml_serde` takes them for strings, sops gives them the type
//! `time` and writes them back in RFC 3339.
//!
//! sops uses Go `yaml.v3`, which tries four layouts: `2020-1-2T3:4:5.6+02:00` (`T` or `t`, with `Z` or an
//! offset), `2020-1-2 3:4:5.6` (no offset: UTC) and `2020-1-2`.

use std::fmt::Write as _;
use std::ops::RangeInclusive;

/// The RFC 3339 text that sops gives to the timestamp of a plain scalar (`2020-01-02T00:00:00Z`); `None`
/// if it is not one, or if its offset reaches 24 hours, which sops refuses to write.
pub(crate) fn read(token: &str) -> Option<String> {
    let mut rest = token;
    let year = fixed(&mut rest, 4)?;
    let month = after(&mut rest, "-", 1..=12)?;
    let day = after(&mut rest, "-", 1..=days_in_month(year, month))?;
    let mut text = format!("{year:04}-{month:02}-{day:02}T");
    if rest.is_empty() {
        text.push_str("00:00:00Z");
        return Some(text);
    }

    let has_offset = rest.starts_with(['T', 't']);
    rest = if has_offset {
        &rest[1..]
    } else {
        rest.strip_prefix(' ')?.trim_start_matches(' ')
    };
    let hour = number(&mut rest, 0..=23)?;
    let minute = after(&mut rest, ":", 0..=59)?;
    let second = after(&mut rest, ":", 0..=59)?;
    // Writing to a String cannot fail.
    let _ = write!(text, "{hour:02}:{minute:02}:{second:02}");
    text.push_str(&fraction(&mut rest)?);
    if has_offset {
        text.push_str(&offset(rest)?);
    } else if rest.is_empty() {
        text.push('Z');
    } else {
        return None;
    }
    Some(text)
}

/// Exactly `count` digits.
fn fixed(rest: &mut &str, count: usize) -> Option<u32> {
    let (digits, tail) = rest.split_at_checked(count)?;
    *rest = tail;
    digits
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| digits.parse().ok())?
}

/// One or two digits, for a number in `range`.
fn number(rest: &mut &str, range: RangeInclusive<u32>) -> Option<u32> {
    let count = rest
        .bytes()
        .take(2)
        .take_while(u8::is_ascii_digit)
        .count()
        .max(1);
    fixed(rest, count).filter(|number| range.contains(number))
}

fn after(rest: &mut &str, separator: &str, range: RangeInclusive<u32>) -> Option<u32> {
    *rest = rest.strip_prefix(separator)?;
    number(rest, range)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The optional fraction of a second, after `.` or `,`: cut to nanoseconds, without its last zeros.
fn fraction(rest: &mut &str) -> Option<String> {
    let Some(tail) = rest.strip_prefix(['.', ',']) else {
        return Some(String::new());
    };
    let count = tail.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, tail) = tail.split_at(count);
    if digits.is_empty() {
        return None;
    }
    *rest = tail;
    let digits = digits[..count.min(9)].trim_end_matches('0');
    Some(if digits.is_empty() {
        String::new()
    } else {
        format!(".{digits}")
    })
}

/// `Z`, or an offset such as `+02:00`. As in Go, 60 minutes are one hour more.
fn offset(text: &str) -> Option<String> {
    if text == "Z" {
        return Some("Z".to_owned());
    }
    let sign = text.chars().next().filter(|sign| "+-".contains(*sign))?;
    let mut rest = &text[1..];
    let hours = fixed(&mut rest, 2)?;
    rest = rest.strip_prefix(':')?;
    let minutes = fixed(&mut rest, 2).filter(|minutes| *minutes <= 60)?;
    let total = hours * 60 + minutes;
    if !rest.is_empty() || total >= 24 * 60 {
        return None;
    }
    Some(if total == 0 {
        "Z".to_owned()
    } else {
        format!("{sign}{:02}:{:02}", total / 60, total % 60)
    })
}

#[cfg(test)]
#[path = "timestamp_tests.rs"]
mod tests;
