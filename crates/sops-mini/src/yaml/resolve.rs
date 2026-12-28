//! The plain scalars that are not strings for sops, while `yaml_serde` takes them for strings.

use super::{number, timestamp};
use crate::format::value_type::ClearValue;

/// The number (`0644`) or the timestamp (`2020-01-01`) that sops reads; `None` for any other text.
pub(crate) fn read(token: &str) -> Option<ClearValue> {
    number::read(token).or_else(|| timestamp::read(token).map(ClearValue::Time))
}
