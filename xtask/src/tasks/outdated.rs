//! `cargo xtask outdated`: the dependencies of the manifests (`Cargo.toml`) that have a newer version,
//! semver-incompatible ones included, as `cargo upgrade --incompatible allow` would write them. Their
//! list fails the task. Updates of `Cargo.lock` alone (indirect dependencies, or a newer version that
//! the requirement already allows) are listed for information only. Nothing is written.

use std::process::Command;

use crate::task::{Args, Task};
use crate::toolchain::cargo_tools::{self, UPGRADE};
use crate::util::{Result, cargo, root};

pub(crate) const TASK: Task = Task {
    name: "outdated",
    about: "list the dependencies of the manifests that have a newer version (an error), and the updates of Cargo.lock alone (information); writes nothing",
    usage: "[--local-tools]",
    run,
};

fn run(args: &Args) -> Result<()> {
    let upgrade = cargo_tools::require(&UPGRADE, args.flag("--local-tools"))?;
    let report = output(cargo().env("PATH", upgrade.path_env()?).args([
        "upgrade",
        "--dry-run",
        "--incompatible",
        "allow",
    ]))?;
    let manifests = outdated_requirements(&report);

    // `cargo update --dry-run`: what `Cargo.lock` alone would get.
    let update = cargo()
        .current_dir(root())
        .args(["update", "--dry-run"])
        .output()?;
    let lock = lock_updates(&String::from_utf8_lossy(&update.stderr));
    if lock.is_empty() {
        println!("Cargo.lock: up to date");
    } else {
        println!("Cargo.lock only (information, `cargo update`):");
        for line in &lock {
            println!("  {line}");
        }
    }

    if manifests.is_empty() {
        println!("Cargo.toml: every dependency is at its latest version");
        return Ok(());
    }
    println!("Cargo.toml: newer versions (`cargo upgrade --incompatible allow`):");
    println!("{report}");
    Err(format!(
        "{} dependenc{} of the manifests ha{} a newer version: {}",
        manifests.len(),
        if manifests.len() == 1 { "y" } else { "ies" },
        if manifests.len() == 1 { "s" } else { "ve" },
        manifests.join(", ")
    )
    .into())
}

/// Standard output of a command that must succeed.
fn output(command: &mut Command) -> Result<String> {
    let output = command.current_dir(root()).output()?;
    if !output.status.success() {
        return Err(format!(
            "{:?} failed: {}",
            command.get_args().collect::<Vec<_>>(),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The dependencies whose requirement `cargo upgrade` would change, from its table:
/// `name  old req  compatible  latest  new req  [note]`, after a `====` line.
pub(crate) fn outdated_requirements(report: &str) -> Vec<String> {
    report
        .lines()
        .skip_while(|line| !line.starts_with("===="))
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            match fields.as_slice() {
                [name, old, _, _, new, ..] if old != new => Some(format!("{name} {old} → {new}")),
                _ => None,
            }
        })
        .collect()
}

/// The `Updating`, `Adding` and `Removing` lines of `cargo update --dry-run`, without the index.
pub(crate) fn lock_updates(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .map(str::trim)
        .filter(|line| {
            ["Updating ", "Adding ", "Removing ", "Downgrading "]
                .iter()
                .any(|verb| line.starts_with(verb))
                && !line.ends_with(" index")
        })
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
#[path = "outdated_tests.rs"]
mod tests;
