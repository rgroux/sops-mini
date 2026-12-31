//! Command-line arguments, close to those of `sops` for the supported commands.

use std::ffi::OsString;
use std::path::PathBuf;

use lexopt::prelude::*;

/// A command to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CommandName {
    Encrypt,
    #[default]
    Decrypt,
    Edit,
    Keygen,
    UpdateKeys,
    Recipients,
    Set,
    Unset,
}

impl CommandName {
    /// Name on the command line.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Encrypt => "encrypt",
            Self::Decrypt => "decrypt",
            Self::Edit => "edit",
            Self::Keygen => "keygen",
            Self::UpdateKeys => "updatekeys",
            Self::Recipients => "recipients",
            Self::Set => "set",
            Self::Unset => "unset",
        }
    }

    /// Long names of the options of the command (besides `--help` and `--version`).
    fn options(self) -> &'static [&'static str] {
        match self {
            Self::Encrypt => &[
                "age",
                "allow-mixed-pq",
                "config",
                "encrypted-regex",
                "in-place",
                "input-type",
                "output-type",
                "quiet",
                "unencrypted-regex",
                "vault-transit",
            ],
            Self::Decrypt => &["in-place", "input-type", "output-type", "quiet"],
            Self::Edit => &[
                "age",
                "allow-mixed-pq",
                "config",
                "encrypted-regex",
                "input-type",
                "output-type",
                "quiet",
                "unencrypted-regex",
                "vault-transit",
            ],
            Self::Keygen => &["classic", "quiet", "save"],
            Self::UpdateKeys => &[
                "add-age",
                "add-vault-transit",
                "age",
                "allow-mixed-pq",
                "config",
                "input-type",
                "output-type",
                "quiet",
                "rm-age",
                "rm-vault-transit",
                "vault-transit",
                "yes",
            ],
            Self::Recipients => &["input-type", "output-type", "quiet"],
            Self::Set => &[
                "input-type",
                "json",
                "key",
                "output-type",
                "quiet",
                "value",
                "value-stdin",
            ],
            Self::Unset => &["input-type", "key", "output-type", "quiet"],
        }
    }
}

/// Parsed arguments of a command.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field per command-line flag, as parsed"
)]
pub(crate) struct Arguments {
    pub(crate) command: CommandName,
    /// Empty for `keygen` without a file.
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
    /// `keygen`: a classic key instead of a post-quantum one.
    pub(crate) classic: bool,
    /// `keygen`: add the key to the key file of the user when no file is given.
    pub(crate) save: bool,
    /// `set`, `unset`: path of the value.
    pub(crate) key: Option<String>,
    /// `set`: the new value, from the command line.
    pub(crate) value: Option<String>,
    /// `set`: the new value is read from standard input.
    pub(crate) value_stdin: bool,
    /// `set`: the new value is JSON.
    pub(crate) json: bool,
}

/// Result of the parsing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Parsed {
    /// The general help, or the help of a command.
    Help(Option<CommandName>),
    Version,
    Run(Box<Arguments>),
}

/// Parses the arguments (without the program name). No argument at all means `--help`.
pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Parsed, String> {
    let arguments: Vec<OsString> = arguments.into_iter().collect();
    if arguments.is_empty() {
        return Ok(Parsed::Help(None));
    }
    if let Some(help) = help_request(&arguments)? {
        return Ok(help);
    }
    let mut parser = lexopt::Parser::from_args(arguments);
    let mut command = None;
    let mut file = None;
    // Long names of the options given, checked against the command once it is known.
    let mut used: Vec<&'static str> = Vec::new();
    // `command` and `file` are set once the loop has checked that they were given.
    let mut result = Arguments::default();
    while let Some(argument) = parser.next().map_err(|error| error.to_string())? {
        if let Some(name) = long_name(&argument) {
            used.push(name);
        }
        match argument {
            Short('V') | Long("version") => return Ok(Parsed::Version),
            Short('i') | Long("in-place") => result.in_place = true,
            Short('y') | Long("yes") => result.yes = true,
            Short('q') | Long("quiet") => result.quiet = true,
            Long("allow-mixed-pq") => result.allow_mixed_pq = true,
            Long("classic") => result.classic = true,
            Long("save") => result.save = true,
            Long("json") => result.json = true,
            Long("value-stdin") => result.value_stdin = true,
            Long("key") => result.key = Some(value(&mut parser)?),
            Long("value") => result.value = Some(value(&mut parser)?),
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
            other => {
                let help = command.map_or_else(
                    || "sops-mini --help".to_owned(),
                    |command: CommandName| format!("sops-mini {} --help", command.name()),
                );
                return Err(format!("{} (see `{help}`)", other.unexpected()));
            }
        }
    }
    result.command = command.ok_or("missing command (see `sops-mini --help`)")?;
    let name = result.command.name();
    if let Some(option) = used
        .iter()
        .find(|option| !result.command.options().contains(option))
    {
        return Err(format!(
            "--{option} does not apply to {name} (see `sops-mini {name} --help`)"
        ));
    }
    result.file = match file {
        Some(file) => file,
        None if result.command == CommandName::Keygen => PathBuf::new(),
        None => return Err(format!("missing file (see `sops-mini {name} --help`)")),
    };
    check_options(&result)?;
    Ok(Parsed::Run(Box::new(result)))
}

/// `--help` or `-h` anywhere (before `--`), or the `help` command: the help to show.
fn help_request(arguments: &[OsString]) -> Result<Option<Parsed>, String> {
    let words: Vec<&str> = arguments
        .iter()
        .map_while(|argument| argument.to_str())
        .take_while(|word| *word != "--")
        .collect();
    if words.first() == Some(&"help") {
        return match words.get(1) {
            None => Ok(Some(Parsed::Help(None))),
            Some(name) => command_name(name).map(|command| Some(Parsed::Help(Some(command)))),
        };
    }
    if words.iter().any(|word| matches!(*word, "-h" | "--help")) {
        let command = words.iter().find_map(|word| command_name(word).ok());
        return Ok(Some(Parsed::Help(command)));
    }
    Ok(None)
}

/// Long name of an option, short options included (`-i` is `in-place`).
fn long_name(argument: &lexopt::Arg<'_>) -> Option<&'static str> {
    const LONG: [&str; 20] = [
        "add-age",
        "add-vault-transit",
        "age",
        "allow-mixed-pq",
        "classic",
        "config",
        "encrypted-regex",
        "in-place",
        "input-type",
        "json",
        "key",
        "output-type",
        "quiet",
        "rm-age",
        "rm-vault-transit",
        "save",
        "unencrypted-regex",
        "value",
        "value-stdin",
        "vault-transit",
    ];
    match argument {
        Short('i') => Some("in-place"),
        Short('q') => Some("quiet"),
        Short('y') | Long("yes") => Some("yes"),
        Long(name) => LONG.iter().find(|long| *long == name).copied(),
        _ => None,
    }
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
        "keygen" => Ok(CommandName::Keygen),
        "updatekeys" => Ok(CommandName::UpdateKeys),
        "recipients" => Ok(CommandName::Recipients),
        "set" => Ok(CommandName::Set),
        "unset" => Ok(CommandName::Unset),
        other => Err(format!(
            "unknown command `{other}` (see `sops-mini --help`)"
        )),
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

/// Refuses options that cannot be used together.
fn check_options(arguments: &Arguments) -> Result<(), String> {
    let sets_recipients = !arguments.age.is_empty() || !arguments.vault.is_empty();
    if arguments.encrypted_regex.is_some() && arguments.unencrypted_regex.is_some() {
        return Err("--encrypted-regex and --unencrypted-regex cannot be used together".to_owned());
    }
    match arguments.command {
        CommandName::Set if arguments.key.is_none() => return Err("set needs --key".to_owned()),
        CommandName::Unset if arguments.key.is_none() => {
            return Err("unset needs --key".to_owned());
        }
        CommandName::Set if arguments.value.is_some() == arguments.value_stdin => {
            return Err("set needs --value or --value-stdin (one of them)".to_owned());
        }
        _ => {}
    }
    if arguments.edits_recipients() && (sets_recipients || arguments.config.is_some()) {
        return Err(
            "--add-* and --rm-* edit the recipients of the file: they cannot be used with --age, \
             --vault-transit or --config"
                .to_owned(),
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
