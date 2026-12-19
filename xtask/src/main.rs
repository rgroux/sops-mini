//! `cargo xtask`: development tasks of the sops-mini workspace (checks, tests, dependency audit,
//! coverage), with the same behaviour on a workstation and in CI. Standard library only.

mod task;
mod tasks;
mod toolchain;
mod util;

use std::process::ExitCode;

fn main() -> ExitCode {
    task::run(tasks::ALL)
}
