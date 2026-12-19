//! `lastmodified` timestamps: RFC 3339, UTC, whole seconds (`2026-12-14T23:40:24Z`), as written by sops.
//!
//! Only writing is needed: on read, sops-mini uses the `lastmodified` text as found in the file (it is
//! the additional data of the MAC). A few lines of `std` avoid a date crate for this single format.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current time as a `lastmodified` value.
pub(crate) fn now() -> String {
    // A clock before 1970 is a broken system clock; the epoch is a harmless fallback.
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    format_unix_seconds(seconds)
}

/// Formats seconds since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn format_unix_seconds(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Converts a number of days since 1970-01-01 into (year, month, day) in the proleptic Gregorian
/// calendar.
///
/// Howard Hinnant's `civil_from_days` algorithm: it counts in 400-year eras starting on March 1st, so
/// that the leap day is the last day of the year and needs no special case.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    // Shift the origin from 1970-01-01 to 0000-03-01.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months counted from March (0) to February (11).
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
#[path = "timestamp_tests.rs"]
mod tests;
