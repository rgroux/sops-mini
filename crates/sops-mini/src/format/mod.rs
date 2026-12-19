//! Textual building blocks of the sops format: document format, encrypted values, clear value types,
//! metadata, timestamps.

mod detect;
pub(crate) mod enc_value;
pub(crate) mod metadata;
pub(crate) mod rules;
pub(crate) mod timestamp;
pub(crate) mod value_type;

pub use detect::{Format, detect_format};
