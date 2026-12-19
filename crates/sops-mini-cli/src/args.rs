//! Command-line arguments, close to those of `sops` for the supported commands.

use std::ffi::OsString;
use std::path::PathBuf;

use lexopt::prelude::*;

/// Help text (`--help`).
pub(crate) const HELP: &str = "\
sops-mini: SOPS-compatible encryption of YAML, JSON and binary files with age and OpenBao / Vault
Transit keys. TOML files are also supported (sops-mini extension, not readable by sops). Like sops, files
whose name is not .yaml, .yml, .json, .toml, .env or .ini are binary files.

Usage: sops-mini <COMMAND> [OPTIONS] <FILE>
Without arguments, sops-mini shows this help.

Commands:
  decrypt     Decrypt a file
  edit        Edit a file in $SOPS_EDITOR / $EDITOR (creates it if missing)
  encrypt     Encrypt a clear file
  recipients  List the recipients of a file
  updatekeys  Set the recipients of a file from .sops.yaml, or add and remove some

Options:
      --add-age <KEYS>     Add age recipients to the file (updatekeys)
      --add-vault-transit <URIS>
                           Add OpenBao / Vault Transit keys to the file (updatekeys)
      --age <KEYS>         age recipients, comma-separated (age1… or age1pq1…)
      --allow-mixed-pq     Allow post-quantum and classic age recipients in one file
      --config <FILE>      .sops.yaml to use (default: searched from the current directory)
      --encrypted-regex <REGEX>
                           New files: encrypt only the values with a key matching REGEX
  -h, --help               Show this help
  -i, --in-place           Write the result to FILE instead of standard output
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --rm-age <KEYS>      Remove age recipients from the file (updatekeys)
      --rm-vault-transit <URIS>
                           Remove OpenBao / Vault Transit keys from the file (updatekeys)
      --unencrypted-regex <REGEX>
                           New files: leave clear the values with a key matching REGEX
      --vault-transit <URIS>
                           OpenBao / Vault Transit keys, comma-separated
                           (https://openbao:8200/v1/transit/keys/name)
  -V, --version            Show the version
  -y, --yes                updatekeys: do not ask for confirmation

Keys: age identities from SOPS_AGE_KEY, SOPS_AGE_KEY_FILE and the user configuration
(sops/age/keys.txt); OpenBao / Vault token from BAO_TOKEN, VAULT_TOKEN or ~/.vault-token.
New files without --age, --vault-transit nor .sops.yaml are encrypted for the public key of the first
of these age identities, with a warning.
updatekeys --add-*/--rm-* starts from the recipients of the file (.sops.yaml is not read). When
updatekeys removes a recipient, the file gets a new data key and every value is encrypted again.
updatekeys also takes several files, directories (searched for sops files, recursively) and quoted
patterns ('secrets/**/*.yaml'): every file is checked before any is written.
";

/// A command to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CommandName {
    Encrypt,
    #[default]
    Decrypt,
    Edit,
    UpdateKeys,
    Recipients,
}

/// Parsed arguments of a command.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per command-line flag, as parsed"
)]
pub(crate) struct Arguments {
    pub(crate) command: CommandName,
    pub(crate) file: PathBuf,
    /// `updatekeys` only: the paths after the first one.
    pub(crate) more_files: Vec<PathBuf>,
    pub(crate) in_place: bool,
    pub(crate) age: Vec<String>,
    pub(crate) vault: Vec<String>,
    pub(crate) add_age: Vec<String>,
    pub(crate) rm_age: Vec<String>,
    pub(crate) add_vault: Vec<String>,
    pub(crate) rm_vault: Vec<String>,
    pub(crate) allow_mixed_pq: bool,
    pub(crate) encrypted_regex: Option<String>,
    pub(crate) unencrypted_regex: Option<String>,
    pub(crate) input_type: Option<String>,
    pub(crate) output_type: Option<String>,
    pub(crate) config: Option<PathBuf>,
    pub(crate) yes: bool,
    pub(crate) quiet: bool,
}

/// Result of the parsing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Parsed {
    Help,
    Version,
    Run(Box<Arguments>),
}

/// Parses the arguments (without the program name). No argument at all means `--help`.
pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Parsed, String> {
    let mut arguments = arguments.into_iter().peekable();
    if arguments.peek().is_none() {
        return Ok(Parsed::Help);
    }
    let mut parser = lexopt::Parser::from_args(arguments);
    let mut command = None;
    let mut file = None;
    // `command` and `file` are set once the loop has checked that they were given.
    let mut result = Arguments::default();
    while let Some(argument) = parser.next().map_err(|error| error.to_string())? {
        match argument {
            Short('h') | Long("help") => return Ok(Parsed::Help),
            Short('V') | Long("version") => return Ok(Parsed::Version),
            Short('i') | Long("in-place") => result.in_place = true,
            Short('y') | Long("yes") => result.yes = true,
            Short('q') | Long("quiet") => result.quiet = true,
            Long("allow-mixed-pq") => result.allow_mixed_pq = true,
            Long("age") => result.age.extend(list(&value(&mut parser)?)),
            Long("vault-transit") => result.vault.extend(list(&value(&mut parser)?)),
            Long("add-age") => result.add_age.extend(list(&value(&mut parser)?)),
            Long("rm-age") => result.rm_age.extend(list(&value(&mut parser)?)),
            Long("add-vault-transit") => result.add_vault.extend(list(&value(&mut parser)?)),
            Long("rm-vault-transit") => result.rm_vault.extend(list(&value(&mut parser)?)),
            Long("encrypted-regex") => result.encrypted_regex = Some(value(&mut parser)?),
            Long("unencrypted-regex") => result.unencrypted_regex = Some(value(&mut parser)?),
            Long("input-type") => result.input_type = Some(value(&mut parser)?),
            Long("output-type") => result.output_type = Some(value(&mut parser)?),
            Long("config") => result.config = Some(PathBuf::from(value(&mut parser)?)),
            Value(text) if command.is_none() => {
                command = Some(command_name(
                    &text.string().map_err(|error| error.to_string())?,
                )?);
            }
            Value(path) if file.is_none() => file = Some(PathBuf::from(path)),
            Value(path) if command == Some(CommandName::UpdateKeys) => {
                result.more_files.push(PathBuf::from(path));
            }
            other => return Err(other.unexpected().to_string()),
        }
    }
    result.command = command.ok_or("missing command (see --help)")?;
    result.file = file.ok_or("missing file (see --help)")?;
    check_options(&result)?;
    Ok(Parsed::Run(Box::new(result)))
}

fn value(parser: &mut lexopt::Parser) -> Result<String, String> {
    parser
        .value()
        .and_then(lexopt::ValueExt::string)
        .map_err(|error| error.to_string())
}

/// Splits a comma-separated list, like sops does for `--age`.
fn list(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
}

fn command_name(text: &str) -> Result<CommandName, String> {
    match text {
        "encrypt" => Ok(CommandName::Encrypt),
        "decrypt" => Ok(CommandName::Decrypt),
        "edit" => Ok(CommandName::Edit),
        "updatekeys" => Ok(CommandName::UpdateKeys),
        "recipients" => Ok(CommandName::Recipients),
        other => Err(format!("unknown command `{other}` (see --help)")),
    }
}

impl Arguments {
    /// True when `--add-*` or `--rm-*` is given: `updatekeys` edits the recipients of the file.
    pub(crate) fn edits_recipients(&self) -> bool {
        !(self.add_age.is_empty()
            && self.rm_age.is_empty()
            && self.add_vault.is_empty()
            && self.rm_vault.is_empty())
    }
}

/// Refuses options that mean nothing for the command.
fn check_options(arguments: &Arguments) -> Result<(), String> {
    let sets_recipients = !arguments.age.is_empty() || !arguments.vault.is_empty();
    let sets_rule = arguments.encrypted_regex.is_some() || arguments.unencrypted_regex.is_some();
    match arguments.command {
        CommandName::UpdateKeys
            if arguments.edits_recipients() && (sets_recipients || arguments.config.is_some()) =>
        {
            Err(
                "--add-* and --rm-* edit the recipients of the file: they cannot be used with \
                 --age, --vault-transit or --config"
                    .to_owned(),
            )
        }
        _ if arguments.edits_recipients() && arguments.command != CommandName::UpdateKeys => Err(
            "--add-age, --rm-age, --add-vault-transit and --rm-vault-transit only apply to \
             updatekeys"
                .to_owned(),
        ),
        _ if arguments.encrypted_regex.is_some() && arguments.unencrypted_regex.is_some() => {
            Err("--encrypted-regex and --unencrypted-regex cannot be used together".to_owned())
        }
        CommandName::Decrypt | CommandName::UpdateKeys | CommandName::Recipients if sets_rule => {
            Err(
                "--encrypted-regex and --unencrypted-regex only apply to encrypt and edit"
                    .to_owned(),
            )
        }
        CommandName::Decrypt | CommandName::Recipients if sets_recipients => {
            Err("--age and --vault-transit only apply to encrypt and edit".to_owned())
        }
        CommandName::Edit | CommandName::UpdateKeys | CommandName::Recipients
            if arguments.in_place =>
        {
            Err("--in-place only applies to encrypt and decrypt".to_owned())
        }
        _ if arguments.yes && arguments.command != CommandName::UpdateKeys => {
            Err("--yes only applies to updatekeys".to_owned())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
