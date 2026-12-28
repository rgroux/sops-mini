//! What the fuzz targets check, as ordinary functions: `fuzz_targets/` gives them the inputs of
//! libFuzzer (`cargo xtask fuzz`), `tests/replay.rs` the seeds and the inputs that once failed (`cargo
//! test`). A check panics when its property does not hold.

pub mod decrypt;
pub mod edit;
#[allow(dead_code)]
mod format;
mod keys;
pub mod round_trip;
mod tree;

// The modules of the command line that rewrite documents, compiled here as they are: a binary crate
// cannot be a dependency.
#[path = "../../../crates/sops-mini-cli/src/edit_value/mod.rs"]
mod edit_value;
#[path = "../../../crates/sops-mini-cli/src/key_path.rs"]
mod key_path;
