//! YAML: the backend, a scanner that locates values and comments in the text, in-place rewriting, the
//! `sops:` section, and the comments that sops encrypted.

pub(crate) mod backend;
mod check;
mod comments;
pub(crate) mod document;
pub(crate) mod metadata;
mod number;
pub(crate) mod rewrite;
mod scalar;
pub(crate) mod scanner;
