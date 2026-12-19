//! What a task is, its arguments, and how `cargo xtask <task>` picks and runs one.

use std::env;
use std::process::ExitCode;

use crate::util::Result;

/// A task: `cargo xtask <name>`.
pub(crate) struct Task {
    /// Name typed after `cargo xtask`.
    pub(crate) name: &'static str,
    /// One-line description shown in the help.
    pub(crate) about: &'static str,
    /// Accepted options shown in the help (e.g. `[--local-tools]`), or empty.
    pub(crate) usage: &'static str,
    pub(crate) run: fn(&Args) -> Result<()>,
}

/// Arguments after the task name: `[word…] [--flag] [--option value | --option=value]`.
pub(crate) struct Args(Vec<String>);

impl Args {
    /// Value of an option: `--key value` or `--key=value`.
    pub(crate) fn value(&self, key: &str) -> Option<&str> {
        let prefix = format!("{key}=");
        self.0.iter().enumerate().find_map(|(index, argument)| {
            if argument == key {
                self.0.get(index + 1).map(String::as_str)
            } else {
                argument.strip_prefix(&prefix)
            }
        })
    }

    /// Arguments that are not options: `cargo xtask deny licenses bans` gives `licenses`, `bans`.
    /// The tasks that take words write their options with a value as `--key=value`.
    pub(crate) fn words(&self) -> impl Iterator<Item = &str> {
        self.0
            .iter()
            .map(String::as_str)
            .filter(|argument| !argument.starts_with('-'))
    }

    /// Whether a flag is present, e.g. `--local-tools`.
    pub(crate) fn flag(&self, key: &str) -> bool {
        self.0.iter().any(|argument| argument == key)
    }
}

/// Runs the task named by the first argument; without one (or with `help`), lists the tasks.
pub(crate) fn run(tasks: &[&Task]) -> ExitCode {
    let mut arguments = env::args().skip(1);
    let name = arguments.next();
    let Some(name) = name.filter(|name| !matches!(name.as_str(), "help" | "-h" | "--help")) else {
        print_help(tasks);
        return ExitCode::SUCCESS;
    };
    let Some(task) = tasks.iter().find(|task| task.name == name) else {
        eprintln!("xtask: unknown task: {name}\n");
        print_help(tasks);
        return ExitCode::FAILURE;
    };
    match (task.run)(&Args(arguments.collect())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask {}: error: {error}", task.name);
            ExitCode::FAILURE
        }
    }
}

fn print_help(tasks: &[&Task]) {
    eprintln!("Usage: cargo xtask <task> [options]\n\nTasks:");
    let width = tasks.iter().map(|task| task.name.len()).max().unwrap_or(0);
    for task in tasks {
        eprintln!("  {:width$}  {}", task.name, task.about);
        if !task.usage.is_empty() {
            eprintln!("  {:width$}    {}", "", task.usage);
        }
    }
}
