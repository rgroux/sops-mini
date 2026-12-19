//! Keys that wrap the data key: recipients (public side) and identities (secret side).

pub(crate) mod age_key;
mod identities;
pub(crate) mod open;
mod recipients;
#[cfg(feature = "vault")]
mod vault_key;
pub(crate) mod wrap;

pub use identities::Identities;
pub use recipients::{Recipients, VaultKey};
