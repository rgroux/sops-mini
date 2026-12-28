//! Modules of the library that say how sops reads numbers, dates and JSON keys written twice, which the usual
//! parsers do not: compiled here as they are, since the library does not export them.

#[path = "../../../crates/sops-mini/src/json/node.rs"]
pub(crate) mod json_node;
#[path = "../../../crates/sops-mini/src/yaml/number.rs"]
pub(crate) mod number;
#[path = "../../../crates/sops-mini/src/yaml/resolve.rs"]
pub(crate) mod resolve;
#[path = "../../../crates/sops-mini/src/yaml/timestamp.rs"]
pub(crate) mod timestamp;
#[path = "../../../crates/sops-mini/src/format/value_type.rs"]
pub(crate) mod value_type;
