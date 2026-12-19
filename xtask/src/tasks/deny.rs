//! `cargo xtask deny`: cargo-deny on the dependencies (licenses, `RustSec` advisories, bans, sources),
//! with `xtask/deny.toml`. The advisories check covers what `cargo audit` reports (same `RustSec`
//! database).

use std::process::Command;

use crate::task::{Args, Task};
use crate::toolchain::cargo_tools::{self, DENY};
use crate::util::{Result, exec, root};

pub(crate) const TASK: Task = Task {
    name: "deny",
    about: "check the dependencies with cargo-deny: licenses, advisories (RustSec), bans, sources",
    usage: "[licenses] [advisories] [bans] [sources] [--local-tools]",
    run,
};

/// The checks of cargo-deny; all of them when none is named.
const CHECKS: &[&str] = &["licenses", "advisories", "bans", "sources"];

/// Configuration of cargo-deny, relative to the workspace root.
const CONFIG: &str = "xtask/deny.toml";

/// Lint levels that `deny.toml` cannot set: the ignored advisories stay visible as warnings, and a
/// skip entry that matches nothing fails the check. Unused advisory, license and source entries fail
/// through `deny.toml`.
const LINTS: &[&str] = &["--warn", "advisory-ignored", "--deny", "unmatched-skip"];

fn run(args: &Args) -> Result<()> {
    let mut checks: Vec<&str> = args.words().collect();
    if let Some(unknown) = checks.iter().find(|check| !CHECKS.contains(check)) {
        return Err(format!("unknown check \"{unknown}\": {}", CHECKS.join(", ")).into());
    }
    if checks.is_empty() {
        checks = CHECKS.to_vec();
    }
    let deny = cargo_tools::require(&DENY, args.flag("--local-tools"))?;
    exec(
        Command::new(deny.program(&DENY))
            .current_dir(root())
            .args(["--locked", "--config", CONFIG, "check"])
            .args(LINTS)
            .args(&checks),
    )
}
