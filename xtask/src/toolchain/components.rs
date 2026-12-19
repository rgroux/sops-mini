//! Components of the rustup toolchain the tasks need: rustfmt and clippy (`verify`),
//! llvm-tools (`coverage`). Added with `rustup component add` when missing.

use std::process::Command;

use crate::util::{cargo, succeeds};

/// A rustup component and how to tell it is usable.
pub(crate) struct Component {
    /// Name for `rustup component add`.
    pub(crate) name: &'static str,
    /// Tasks that need it, shown by `cargo xtask tools`.
    pub(crate) used_by: &'static str,
    pub(crate) present: fn() -> bool,
}

pub(crate) const COMPONENTS: &[Component] = &[
    Component {
        name: "rustfmt",
        used_by: "verify",
        present: || succeeds(Command::new("rustfmt").arg("--version")),
    },
    Component {
        name: "clippy",
        used_by: "verify",
        present: || succeeds(cargo().args(["clippy", "--version"])),
    },
    Component {
        name: "llvm-tools",
        used_by: "coverage",
        present: super::llvm::installed,
    },
];

/// What [`ensure`] found.
pub(crate) enum Outcome {
    Present,
    Added,
    /// Could not be added: what to do.
    Missing(String),
}

/// Checks a component and adds it when missing.
pub(crate) fn ensure(component: &Component) -> Outcome {
    if (component.present)() {
        Outcome::Present
    } else if add(component.name) && (component.present)() {
        Outcome::Added
    } else {
        Outcome::Missing(format!("run `rustup component add {}`", component.name))
    }
}

/// `rustup component add`, quiet and tried once: where its server is out of reach, rustup retries
/// for minutes.
pub(crate) fn add(name: &str) -> bool {
    succeeds(
        Command::new("rustup")
            .args(["component", "add", name])
            .env("RUSTUP_MAX_RETRIES", "0"),
    )
}
