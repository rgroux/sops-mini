//! External tools of the tasks: rustup components, the LLVM tools of the coverage, Zig for `dist`,
//! and cargo subcommands taken from the system or installed into `.tools/` (always with `rustup` or
//! `cargo install`: xtask runs no shell, curl or tar).

pub(crate) mod cargo_tools;
pub(crate) mod components;
pub(crate) mod llvm;
pub(crate) mod zig;
