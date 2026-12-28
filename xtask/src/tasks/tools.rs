//! `cargo xtask tools`: checks every tool the tasks need and installs the missing ones, in one go.

use crate::task::{Args, Task};
use crate::toolchain::cargo_tools::{
    self, DEB, DENY, FUZZ, GENERATE_RPM, LLVM_COV, UPGRADE, ZIGBUILD,
};
use crate::toolchain::components::{self, COMPONENTS, Outcome};
use crate::toolchain::zig;
use crate::util::Result;

pub(crate) const TASK: Task = Task {
    name: "tools",
    about: "check every tool the tasks need (rustfmt, clippy, llvm-tools, cargo-deny, cargo-llvm-cov, cargo-fuzz, cargo-edit, the dist tools), install the missing ones",
    usage: "[--local-tools]",
    run,
};

/// One line of the table: tool, tasks that use it, state, whether it is usable.
struct Row {
    tool: &'static str,
    used_by: &'static str,
    state: String,
    ok: bool,
}

fn run(args: &Args) -> Result<()> {
    let mut rows = Vec::new();

    // Components live in the rustup toolchain: `--local-tools` does not apply to them.
    for component in COMPONENTS {
        let (state, ok) = match components::ensure(component) {
            Outcome::Present => ("present (rustup component)".to_owned(), true),
            Outcome::Added => ("added now (rustup component)".to_owned(), true),
            Outcome::Missing(what_to_do) => (format!("MISSING: {what_to_do}"), false),
        };
        rows.push(Row {
            tool: component.name,
            used_by: component.used_by,
            state,
            ok,
        });
    }
    for tool in [
        &DENY,
        &LLVM_COV,
        &FUZZ,
        &UPGRADE,
        &ZIGBUILD,
        &DEB,
        &GENERATE_RPM,
    ] {
        let (state, ok) = match cargo_tools::find(tool, args.flag("--local-tools")) {
            Ok(found) => (found.describe(), true),
            Err(error) => (format!("MISSING: {error}"), false),
        };
        rows.push(Row {
            tool: tool.name,
            used_by: tool.used_by,
            state,
            ok,
        });
    }
    // Zig is not a cargo tool: downloaded into `.tools/zig/` when missing.
    let (state, ok) = match zig::find(args.flag("--local-tools")) {
        Ok(zig) => (zig.describe(), true),
        Err(error) => (format!("MISSING: {error}"), false),
    };
    rows.push(Row {
        tool: "zig",
        used_by: "dist",
        state,
        ok,
    });

    print_table(&rows);
    let missing: Vec<&str> = rows
        .iter()
        .filter(|row| !row.ok)
        .map(|row| row.tool)
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("not available: {}", missing.join(", ")).into())
    }
}

fn print_table(rows: &[Row]) {
    let tool_width = rows
        .iter()
        .map(|row| row.tool.len())
        .max()
        .unwrap_or(0)
        .max(4);
    let used_width = rows
        .iter()
        .map(|row| row.used_by.len())
        .max()
        .unwrap_or(0)
        .max(7);
    println!(
        "\n  {:<tool_width$}  {:<used_width$}  state",
        "tool", "used by"
    );
    for row in rows {
        let mark = if row.ok { "✔" } else { "✘" };
        println!(
            "{mark} {:<tool_width$}  {:<used_width$}  {}",
            row.tool, row.used_by, row.state
        );
    }
}
