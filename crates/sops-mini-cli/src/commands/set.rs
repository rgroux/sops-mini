//! `sops-mini set` and `unset`: set or remove one value of an encrypted file, in place. The data key
//! and the encryption rule of the file are kept; comments and layout are kept (YAML, TOML).

use std::io::Read as _;
use std::path::Path;

use zeroize::Zeroizing;

use super::files::{is_stdin, read_input, write_atomically};
use super::format_of;
use crate::args::{Arguments, CommandName};
use crate::edit_value::{self, Change};
use crate::error::CliError;
use crate::key_path::KeyPath;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let file = &arguments.file;
    if is_stdin(file) {
        return Err(CliError::message(format!(
            "{} changes a file in place: standard input cannot be used",
            arguments.command.name()
        )));
    }
    let format = format_of(arguments)?;
    let path =
        KeyPath::parse(arguments.key.as_deref().unwrap_or_default()).map_err(CliError::message)?;
    let change = match arguments.command {
        CommandName::Set => Change::Set(new_value(arguments)?),
        _ => Change::Unset,
    };
    let existing = read_input(file)?;
    let identities = keys_lookup::identities()?;
    let clear = Zeroizing::new(sops_mini::decrypt(&existing, format, &identities)?);
    let edited = edit_value::apply(&clear, format, &path, &change)
        .map_err(|error| CliError::message(format!("{}: {error}", file.display())))?;
    let output = sops_mini::reencrypt(&existing, &edited, format, &identities)?;
    write_atomically(file, output.as_bytes())
}

/// `--value` or standard input (`--value-stdin`, one final new line removed); JSON with `--json`.
fn new_value(arguments: &Arguments) -> Result<serde_json::Value, CliError> {
    let text = if let Some(value) = &arguments.value {
        Zeroizing::new(value.clone())
    } else {
        let mut text = Zeroizing::new(String::new());
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CliError::io(Path::new("<stdin>"), error))?;
        if text.ends_with('\n') {
            text.pop();
            if text.ends_with('\r') {
                text.pop();
            }
        }
        text
    };
    if arguments.json {
        serde_json::from_str(&text)
            .map_err(|error| CliError::message(format!("the value is not valid JSON: {error}")))
    } else {
        Ok(serde_json::Value::String(text.to_string()))
    }
}
