//! TOML support (feature `toml`): a sops-mini extension, files are not readable by sops.

pub(crate) mod backend;
mod metadata;
mod walk;
