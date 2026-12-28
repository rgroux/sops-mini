//! `cargo xtask publish-check`: packages every published crate and builds it from its package, as
//! `cargo publish` would (included files, metadata, dependencies on the crates.io versions). Cargo uses
//! the packages of the workspace for the versions not yet published, as `cargo publish --workspace`
//! does.

use crate::task::{Args, Task};
use crate::util::{Result, cargo, exec};

pub(crate) const TASK: Task = Task {
    name: "publish-check",
    about: "package the crates and build them from their packages, as cargo publish would",
    usage: "[--allow-dirty]",
    run,
};

fn run(args: &Args) -> Result<()> {
    let mut command = cargo();
    command.args(["package", "--workspace", "--locked"]);
    for unpublished in ["sops-mini-fuzz", "xtask"] {
        command.args(["--exclude", unpublished]);
    }
    if args.flag("--allow-dirty") {
        command.arg("--allow-dirty");
    }
    exec(&mut command)
}
