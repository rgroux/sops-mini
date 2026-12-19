//! What every file format shares: the operations of the API, the backend trait, the handling of one
//! value, and the skeleton of the formats parsed into a tree (TOML, JSON).

pub(crate) mod backend;
pub(crate) mod operations;
#[cfg(any(feature = "toml", feature = "json"))]
pub(crate) mod structured;
pub(crate) mod value;
