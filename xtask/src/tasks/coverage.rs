//! `cargo xtask coverage`: the test coverage of the workspace with cargo-llvm-cov, every test run
//! once instrumented, the programs they start included (they must end normally to write their data).
//! Prints the total and the least covered files; writes the summary to `target/coverage/summary.txt`,
//! and with `--html` a report in `target/coverage/html/`.
//!
//! The interoperability tests (`#[ignore]`) are run too when a `sops` binary is found (`--sops PATH`,
//! `$SOPS_BIN`, then `PATH`), the OpenBao / Vault one only when `BAO_ADDR` and `BAO_TOKEN` (or `VAULT_*`) are set;
//! `--no-interop` leaves them out.

use std::fs;

use crate::task::{Args, Task};
use crate::tasks::interop;
use crate::toolchain::cargo_tools::{self, LLVM_COV};
use crate::toolchain::llvm;
use crate::util::{Result, cargo, exec, root};

pub(crate) const TASK: Task = Task {
    name: "coverage",
    about: "test coverage with cargo-llvm-cov: total, least covered files, --html report (target/coverage/)",
    usage: "[--html] [--lowest N] [--local-tools] [--sops PATH | --no-interop]",
    run,
};

/// Where the summary and the report go, relative to the workspace root.
const OUTPUT: &str = "target/coverage";

/// The least covered files shown, by default.
const LOWEST: usize = 15;

/// Files left out of the report: the xtask crate, `tests/` directories (the fuzz crate is in one),
/// `*_tests.rs` files and the test helpers compiled only for unit tests (`test_support.rs`).
const IGNORED: &str = r"(^|/)(xtask|tests)/|(^|/)[A-Za-z0-9_]*tests\.rs$|(^|/)test_support\.rs$";

fn run(args: &Args) -> Result<()> {
    let lowest = match args.value("--lowest") {
        Some(count) => count
            .parse()
            .map_err(|_| format!("--lowest {count}: a number"))?,
        None => LOWEST,
    };
    let llvm_cov = cargo_tools::require(&LLVM_COV, args.flag("--local-tools"))?;
    let path = llvm_cov.path_env()?;
    let llvm = llvm::resolve()?;
    let llvm_cov = || {
        let mut command = cargo();
        command.env("PATH", &path).arg("llvm-cov");
        if let Some(llvm) = &llvm {
            command
                .env("LLVM_COV", &llvm.cov)
                .env("LLVM_PROFDATA", &llvm.profdata);
        }
        command
    };

    // The data of earlier runs is removed first: with `--no-report`, cargo-llvm-cov keeps it, and the
    // binaries of older code would count as code never run.
    exec(llvm_cov().args(["clean", "--workspace"]))?;

    // The tests, once, all of them even after a failure; the reports read their data. A failure is
    // reported once the coverage is shown.
    let mut tests = llvm_cov();
    tests.args([
        "--workspace",
        "--all-features",
        "--locked",
        "--no-fail-fast",
        "--no-report",
    ]);
    let harness = interop::include(&mut tests, args);
    if !harness.is_empty() {
        tests.arg("--").args(harness);
    }
    let tests = exec(&mut tests);

    let report = llvm_cov()
        .args([
            "report",
            "--summary-only",
            "--ignore-filename-regex",
            IGNORED,
        ])
        .output()?;
    if !report.status.success() {
        return Err(format!(
            "cargo llvm-cov report: {}",
            String::from_utf8_lossy(&report.stderr)
        )
        .into());
    }
    let summary = String::from_utf8_lossy(&report.stdout).into_owned();
    let output = root().join(OUTPUT);
    fs::create_dir_all(&output)?;
    fs::write(output.join("summary.txt"), &summary)?;
    print_summary(&parse(&summary), lowest);
    println!("summary: {OUTPUT}/summary.txt");

    if args.flag("--html") {
        exec(
            llvm_cov()
                .args(["report", "--html", "--ignore-filename-regex", IGNORED])
                .arg("--output-dir")
                .arg(&output),
        )?;
        println!("report: {OUTPUT}/html/index.html");
    }
    tests.map_err(|error| {
        format!("some tests failed, the coverage counts the others: {error}").into()
    })
}

/// Prints the least covered files, then the total.
fn print_summary(rows: &[Coverage], lowest: usize) {
    let mut files: Vec<&Coverage> = rows.iter().filter(|row| row.name != "TOTAL").collect();
    files.sort_by(|a, b| a.lines_percent().total_cmp(&b.lines_percent()));
    println!("\nleast covered files (lines):");
    for file in files.iter().take(lowest) {
        println!(
            "  {:>6.2}%  {:>5} of {:>5} lines missed  {}",
            file.lines_percent(),
            file.lines_missed,
            file.lines,
            file.name
        );
    }
    if let Some(total) = rows.iter().find(|row| row.name == "TOTAL") {
        println!(
            "\ncoverage: {:.2}% of the lines ({} missed of {}), {:.2}% of the functions",
            total.lines_percent(),
            total.lines_missed,
            total.lines,
            total.functions_percent()
        );
    }
}

/// The coverage of a file (or `TOTAL`), from the summary of cargo-llvm-cov.
#[derive(Debug, PartialEq)]
struct Coverage {
    name: String,
    functions: u64,
    functions_missed: u64,
    lines: u64,
    lines_missed: u64,
}

impl Coverage {
    fn lines_percent(&self) -> f64 {
        percent(self.lines, self.lines_missed)
    }

    fn functions_percent(&self) -> f64 {
        percent(self.functions, self.functions_missed)
    }
}

fn percent(total: u64, missed: u64) -> f64 {
    if total == 0 {
        100.0
    } else {
        // Counts of lines: far below the precision of f64.
        #[expect(clippy::cast_precision_loss, reason = "counts of lines")]
        let ratio = (total - missed) as f64 / total as f64;
        ratio * 100.0
    }
}

/// The rows of the summary: `Filename Regions Missed Cover Functions Missed
/// Executed Lines Missed Cover Branches Missed Cover`.
fn parse(summary: &str) -> Vec<Coverage> {
    summary
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 10 || !fields[3].ends_with('%') {
                return None;
            }
            let number = |index: usize| fields[index].parse::<u64>().ok();
            Some(Coverage {
                name: fields[0].to_string(),
                functions: number(4)?,
                functions_missed: number(5)?,
                lines: number(7)?,
                lines_missed: number(8)?,
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "coverage_tests.rs"]
mod tests;
