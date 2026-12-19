//! `sops-mini updatekeys`: sets the recipients of a file to those of `.sops.yaml` (or of the command
//! line), or adds and removes some (`--add-*`, `--rm-*`), after showing the change and asking for
//! confirmation (unless `--yes`). Removing a recipient gives the file a new data key. Several files,
//! directories and patterns are taken: every file is checked before any is written.

use std::io::{self, BufRead as _, Write as _};
use std::path::{Path, PathBuf};

use sops_mini::{Format, Identities, Options, Recipients, VaultKey, detect_format};
use zeroize::Zeroizing;

use super::files::{read_input, write_atomically};
use super::settings::{Fallback, settings_for};
use super::{format_of, recipient_names, targets};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let single = arguments.more_files.is_empty()
        && !targets::is_directory(&arguments.file)
        && !targets::is_pattern(&arguments.file);
    let paths = if single {
        vec![arguments.file.clone()]
    } else if arguments.input_type.is_some() {
        return Err(CliError::message(
            "--input-type only applies to a single file",
        ));
    } else {
        let mut paths = vec![arguments.file.clone()];
        paths.extend(arguments.more_files.iter().cloned());
        targets::resolve(&paths)?
    };
    let identities = keys_lookup::identities()?;

    // 1. Every file is checked, and its new content computed, before any is written.
    let mut changes = Vec::new();
    for path in &paths {
        let format = if single {
            format_of(arguments)?
        } else {
            detect_format(path)?
        };
        match plan(arguments, path, format, &identities).map_err(|error| in_file(path, error))? {
            Some(change) => changes.push(change),
            None => eprintln!("{}: recipients already up to date", path.display()),
        }
    }
    if changes.is_empty() {
        return Ok(());
    }

    // 2. The changes are shown, then confirmed.
    for change in &changes {
        eprintln!("Recipients of {}:", change.path.display());
        for recipient in &change.added {
            eprintln!("+ {recipient}");
        }
        for recipient in &change.removed {
            eprintln!("- {recipient}");
        }
        if !change.removed.is_empty() {
            eprintln!("A recipient is removed: new data key, every value is encrypted again.");
        }
    }
    if !arguments.yes && !confirm()? {
        eprintln!("Recipients not changed.");
        return Ok(());
    }

    // 3. Each file is written atomically; a failure stops, and says what was done.
    write_all(&changes)
}

/// Writes the files one after the other; a failure stops, and lists the files updated and left.
fn write_all(changes: &[Change]) -> Result<(), CliError> {
    for (index, change) in changes.iter().enumerate() {
        if let Err(error) = write(change) {
            report_partial(&changes[..index], &changes[index..]);
            return Err(in_file(&change.path, error));
        }
        if change.removed.is_empty() {
            eprintln!("{}: recipients updated", change.path.display());
        } else {
            eprintln!(
                "{}: recipients updated, new data key",
                change.path.display()
            );
        }
    }
    Ok(())
}

/// The new content of a file, computed but not written yet.
struct Change {
    path: PathBuf,
    original: Zeroizing<String>,
    updated: String,
    added: Vec<String>,
    removed: Vec<String>,
}

/// Checks one file and computes its new content; `None` when its recipients are already right.
fn plan(
    arguments: &Arguments,
    path: &Path,
    format: Format,
    identities: &Identities,
) -> Result<Option<Change>, CliError> {
    let original = read_input(path)?;
    let current = sops_mini::recipients(&original, format)?;
    let (wanted, options) = if arguments.edits_recipients() {
        let options = Options::new().with_allow_mixed_pq(arguments.allow_mixed_pq);
        (edited(&current, arguments)?, options)
    } else {
        settings_for(arguments, path, Fallback::Refused)?
    };
    let (added, removed) = differences(&current, &wanted);
    if added.is_empty() && removed.is_empty() {
        return Ok(None);
    }
    // A removed recipient may keep an old copy of the file, and so the data key: replace it.
    let updated = if removed.is_empty() {
        sops_mini::update_recipients(&original, format, identities, &wanted, &options)?
    } else {
        sops_mini::rotate(&original, format, identities, &wanted, &options)?
    };
    Ok(Some(Change {
        path: path.to_owned(),
        original,
        updated,
        added,
        removed,
    }))
}

/// Writes a new content, unless the file changed since it was checked.
fn write(change: &Change) -> Result<(), CliError> {
    if read_input(&change.path)? != change.original {
        return Err(CliError::message("the file changed since it was checked"));
    }
    write_atomically(&change.path, change.updated.as_bytes())
}

/// After a failed write: the files already updated, and those left as they were.
fn report_partial(done: &[Change], left: &[Change]) {
    if done.is_empty() {
        return;
    }
    eprintln!("Updated:");
    for change in done {
        eprintln!("  {}", change.path.display());
    }
    eprintln!("Not updated:");
    for change in left {
        eprintln!("  {}", change.path.display());
    }
}

/// An error about one file, named in the message.
fn in_file(path: &Path, error: CliError) -> CliError {
    match error {
        CliError::Io { .. } => error,
        other => CliError::message(format!("{}: {other}", path.display())),
    }
}

/// The recipients of the file with `--rm-*` removed and `--add-*` added. Removing a recipient that the
/// file does not have, adding one that it has, or removing them all is an error.
fn edited(current: &Recipients, arguments: &Arguments) -> Result<Recipients, CliError> {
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
    let not_recipient = |name: &str| CliError::message(format!("{name} is not a recipient"));
    let already = |name: &str| CliError::message(format!("{name} is already a recipient"));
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
        return Err(CliError::message("cannot remove the last recipient"));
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

#[cfg(test)]
#[path = "updatekeys_tests.rs"]
mod tests;
