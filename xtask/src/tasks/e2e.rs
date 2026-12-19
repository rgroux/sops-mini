//! `cargo xtask e2e`: the end-to-end tests alone, i.e. the `tests/e2e.rs` target of every crate of the
//! workspace, all features enabled. The interoperability tests among them are run too when a `sops`
//! binary is found (`--sops=PATH`, `$SOPS_BIN`, then `PATH`), the OpenBao / Vault one only when `BAO_ADDR` and
//! `BAO_TOKEN` (or `VAULT_*`) are set; `--no-interop` leaves them out.

use crate::task::{Args, Task};
use crate::tasks::interop;
use crate::util::{Result, cargo, exec};

pub(crate) const TASK: Task = Task {
    name: "e2e",
    about: "end-to-end tests alone: the tests/e2e.rs target of every crate, with the sops interoperability tests when sops is found",
    usage: "[test name filter] [--nocapture] [--sops=PATH | --no-interop]",
    run,
};

fn run(args: &Args) -> Result<()> {
    let mut command = cargo();
    command.args([
        "test",
        "--workspace",
        "--all-features",
        "--locked",
        "--test",
        "e2e",
    ]);
    // Arguments of the test harness: words after the task name filter the tests by name.
    let mut harness: Vec<&str> = args.words().collect();
    if args.flag("--nocapture") {
        harness.push("--nocapture");
    }
    harness.extend(interop::include(&mut command, args));
    if !harness.is_empty() {
        command.arg("--").args(harness);
    }
    exec(&mut command)
}
