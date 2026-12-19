//! `sops-mini updatekeys`: sets the recipients of a file to those of `.sops.yaml` (or of the command
//! line), after showing the change and asking for confirmation (unless `--yes`).

use std::io::{self, BufRead as _, Write as _};
use std::path::Path;

use sops_mini::Recipients;

use super::files::{read_input, write_atomically};
use super::settings::{Fallback, settings_for};
use super::{format_of, recipient_names};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let format = format_of(arguments)?;
    let existing = read_input(&arguments.file)?;
    let current = sops_mini::recipients(&existing, format)?;
    let (wanted, options) = settings_for(arguments, &arguments.file, Fallback::Refused)?;

    let (added, removed) = differences(&current, &wanted);
    if added.is_empty() && removed.is_empty() {
        eprintln!(
            "{}: recipients already up to date",
            arguments.file.display()
        );
        return Ok(());
    }
    eprintln!("Recipients of {}:", arguments.file.display());
    for recipient in &added {
        eprintln!("+ {recipient}");
    }
    for recipient in &removed {
        eprintln!("- {recipient}");
    }
    if !arguments.yes && !confirm()? {
        eprintln!("Recipients not changed.");
        return Ok(());
    }
    let identities = keys_lookup::identities()?;
    let updated = sops_mini::update_recipients(&existing, format, &identities, &wanted, &options)?;
    write_atomically(&arguments.file, updated.as_bytes())?;
    eprintln!("{}: recipients updated", arguments.file.display());
    Ok(())
}

/// Recipients added and removed, as shown to the user.
fn differences(current: &Recipients, wanted: &Recipients) -> (Vec<String>, Vec<String>) {
    let (current, wanted) = (recipient_names(current), recipient_names(wanted));
    let added = wanted
        .iter()
        .filter(|name| !current.contains(name))
        .cloned()
        .collect();
    let removed = current
        .iter()
        .filter(|name| !wanted.contains(name))
        .cloned()
        .collect();
    (added, removed)
}

fn confirm() -> Result<bool, CliError> {
    let stdin_error = |error| CliError::io(Path::new("<stdin>"), error);
    eprint!("Is this okay? (y/n) ");
    io::stderr().flush().map_err(stdin_error)?;
    let mut answer = String::new();
    io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(stdin_error)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}
