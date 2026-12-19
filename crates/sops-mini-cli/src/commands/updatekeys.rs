//! `sops-mini updatekeys`: sets the recipients of a file to those of `.sops.yaml` (or of the command
//! line), or adds and removes some (`--add-*`, `--rm-*`), after showing the change and asking for
//! confirmation (unless `--yes`). Removing a recipient gives the file a new data key.

use std::io::{self, BufRead as _, Write as _};
use std::path::Path;

use sops_mini::{Options, Recipients, VaultKey};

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
    let (wanted, options) = if arguments.edits_recipients() {
        let options = Options::new().with_allow_mixed_pq(arguments.allow_mixed_pq);
        (edited(&current, arguments)?, options)
    } else {
        settings_for(arguments, &arguments.file, Fallback::Refused)?
    };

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
    if !removed.is_empty() {
        eprintln!("A recipient is removed: new data key, every value is encrypted again.");
    }
    if !arguments.yes && !confirm()? {
        eprintln!("Recipients not changed.");
        return Ok(());
    }
    let identities = keys_lookup::identities()?;
    // A removed recipient may keep an old copy of the file, and so the data key: replace it.
    let updated = if removed.is_empty() {
        sops_mini::update_recipients(&existing, format, &identities, &wanted, &options)?
    } else {
        sops_mini::rotate(&existing, format, &identities, &wanted, &options)?
    };
    write_atomically(&arguments.file, updated.as_bytes())?;
    if removed.is_empty() {
        eprintln!("{}: recipients updated", arguments.file.display());
    } else {
        eprintln!(
            "{}: recipients updated, new data key",
            arguments.file.display()
        );
    }
    Ok(())
}

/// The recipients of the file with `--rm-*` removed and `--add-*` added. Removing a recipient that the
/// file does not have, adding one that it has, or removing them all is an error.
fn edited(current: &Recipients, arguments: &Arguments) -> Result<Recipients, CliError> {
    let file = arguments.file.display();
    let parse = |uris: &[String]| -> Result<Vec<(String, VaultKey)>, CliError> {
        uris.iter()
            .map(|uri| Ok((uri.clone(), VaultKey::from_uri(uri)?)))
            .collect()
    };
    let (add_vault, rm_vault) = (parse(&arguments.add_vault)?, parse(&arguments.rm_vault)?);
    let both = arguments
        .add_age
        .iter()
        .find(|age| arguments.rm_age.contains(age))
        .or_else(|| {
            add_vault
                .iter()
                .find(|(_, key)| rm_vault.iter().any(|(_, removed)| removed == key))
                .map(|(uri, _)| uri)
        });
    if let Some(name) = both {
        return Err(CliError::message(format!(
            "{name} is both added and removed"
        )));
    }
    let not_recipient =
        |name: &str| CliError::message(format!("{file}: {name} is not a recipient"));
    let already = |name: &str| CliError::message(format!("{file}: {name} is already a recipient"));
    let mut result = current.clone();
    for age in &arguments.rm_age {
        if !result.age().contains(age) {
            return Err(not_recipient(age));
        }
        result = result.without_age(age);
    }
    for (uri, key) in &rm_vault {
        if !result.vault().contains(key) {
            return Err(not_recipient(uri));
        }
        result = result.without_vault(key);
    }
    for age in &arguments.add_age {
        if result.age().contains(age) {
            return Err(already(age));
        }
        result = result.with_age(age.clone());
    }
    for (uri, key) in add_vault {
        if result.vault().contains(&key) {
            return Err(already(&uri));
        }
        result = result.with_vault(key);
    }
    if result.is_empty() {
        return Err(CliError::message(format!(
            "{file}: cannot remove the last recipient"
        )));
    }
    Ok(result)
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
