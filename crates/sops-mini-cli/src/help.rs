//! Help texts: the full help (`--help`, or no argument: the general help followed by the help of every
//! command) and the help of one command (`sops-mini <COMMAND> --help`, or `sops-mini help <COMMAND>`).

use crate::args::CommandName;

/// General help: the commands and the options of every command (the start of the full help).
pub(crate) const GENERAL: &str = "\
sops-mini: SOPS-compatible encryption of YAML, JSON and binary files with age and OpenBao / Vault
Transit keys. TOML files are also supported (sops-mini extension, not readable by sops). Like sops, files
whose name is not .yaml, .yml, .json, .toml, .env or .ini are binary files.

Usage: sops-mini <COMMAND> [OPTIONS] <FILE>
       sops-mini help <COMMAND>
Without arguments, sops-mini shows this help.

Commands:
  decrypt     Decrypt a file
  edit        Edit a file in $SOPS_EDITOR / $EDITOR (creates it if missing)
  encrypt     Encrypt a clear file
  recipients  List the recipients of a file
  set         Set one value of a file, in place
  unset       Remove one value of a file, in place
  updatekeys  Set the recipients of a file from .sops.yaml, or add and remove some

Options of every command:
  -h, --help               Show this help; with a command, the help of that command only
  -q, --quiet              Do not show warnings (errors are still shown)
  -V, --version            Show the version

Keys: age identities from SOPS_AGE_KEY, SOPS_AGE_KEY_FILE and the user configuration
(sops/age/keys.txt); OpenBao / Vault token from BAO_TOKEN, VAULT_TOKEN or ~/.vault-token.
`sops-mini <COMMAND> --help` shows the help of one command; the help of every command follows.
";

const ENCRYPT: &str = "\
sops-mini encrypt: encrypt a clear file, with a new data key.

Usage: sops-mini encrypt [OPTIONS] <FILE>

Options:
      --age <KEYS>         age recipients, comma-separated (age1… or age1pq1…)
      --allow-mixed-pq     Allow post-quantum and classic age recipients in one file
      --config <FILE>      .sops.yaml to use (default: searched from the current directory)
      --encrypted-regex <REGEX>
                           Encrypt only the values with a key matching REGEX
  -h, --help               Show this help
  -i, --in-place           Write the result to FILE instead of standard output
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --unencrypted-regex <REGEX>
                           Leave clear the values with a key matching REGEX
      --vault-transit <URIS>
                           OpenBao / Vault Transit keys, comma-separated
                           (https://openbao:8200/v1/transit/keys/name)

Recipients: --age and --vault-transit, else the first matching creation rule of .sops.yaml, else the
public key of the first age identity (SOPS_AGE_KEY, SOPS_AGE_KEY_FILE, sops/age/keys.txt), with a
warning.

Examples:
  sops-mini encrypt -i secrets.yaml
  sops-mini encrypt --age age1… --encrypted-regex '^(password|token)$' config.yaml > config.enc.yaml
";

const DECRYPT: &str = "\
sops-mini decrypt: decrypt a file. Every value and the MAC of the file are verified.

Usage: sops-mini decrypt [OPTIONS] <FILE>

Options:
  -h, --help               Show this help
  -i, --in-place           Write the result to FILE instead of standard output
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)

Keys: age identities from SOPS_AGE_KEY, SOPS_AGE_KEY_FILE and sops/age/keys.txt, tried first; then
the OpenBao / Vault token from BAO_TOKEN, VAULT_TOKEN or ~/.vault-token.

Examples:
  sops-mini decrypt secrets.yaml
  cat secrets.yaml | sops-mini decrypt --input-type yaml -
";

const EDIT: &str = "\
sops-mini edit: open the clear content in $SOPS_EDITOR / $EDITOR (default vi), then encrypt it back
with the same data key. A missing file is created, encrypted like with `encrypt`.

Usage: sops-mini edit [OPTIONS] <FILE>

Options:
      --age <KEYS>         New file: age recipients, comma-separated (age1… or age1pq1…)
      --allow-mixed-pq     Allow post-quantum and classic age recipients in one file
      --config <FILE>      .sops.yaml to use (default: searched from the current directory)
      --encrypted-regex <REGEX>
                           New file: encrypt only the values with a key matching REGEX
  -h, --help               Show this help
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --unencrypted-regex <REGEX>
                           New file: leave clear the values with a key matching REGEX
      --vault-transit <URIS>
                           New file: OpenBao / Vault Transit keys, comma-separated
                           (https://openbao:8200/v1/transit/keys/name)

Examples:
  sops-mini edit secrets.yaml
  SOPS_EDITOR='code --wait' sops-mini edit new.yaml
";

const UPDATEKEYS: &str = "\
sops-mini updatekeys: set the recipients of files from .sops.yaml (or --age / --vault-transit), or add
and remove some (--add-*, --rm-*), after showing the change and asking for confirmation.

Usage: sops-mini updatekeys [OPTIONS] <PATH>...

Options:
      --add-age <KEYS>     Add age recipients to those of the file
      --add-vault-transit <URIS>
                           Add OpenBao / Vault Transit keys to those of the file
      --age <KEYS>         age recipients, comma-separated (age1… or age1pq1…)
      --allow-mixed-pq     Allow post-quantum and classic age recipients in one file
      --config <FILE>      .sops.yaml to use (default: searched from the current directory)
  -h, --help               Show this help
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name; one file only)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --rm-age <KEYS>      Remove age recipients from the file
      --rm-vault-transit <URIS>
                           Remove OpenBao / Vault Transit keys from the file
      --vault-transit <URIS>
                           OpenBao / Vault Transit keys, comma-separated
                           (https://openbao:8200/v1/transit/keys/name)
  -y, --yes                Do not ask for confirmation

--add-* and --rm-* (comma-separated, repeatable) start from the recipients of the file; .sops.yaml is
not read. Removing an absent recipient, adding a present one or removing the last one is an error.
When a recipient is removed, the file gets a new data key and every value is encrypted again.

PATH is a file, a directory (searched recursively for sops files, without .git, target and symbolic
links) or a quoted pattern ('secrets/**/*.yaml'). Every file is checked before any is written.

Examples:
  sops-mini updatekeys secrets.yaml
  sops-mini updatekeys --add-age age1new… --rm-age age1old… secrets.yaml
  sops-mini updatekeys -y --rm-age age1old… secrets/
";

const RECIPIENTS: &str = "\
sops-mini recipients: list the recipients of a file, one per line, without decrypting it.

Usage: sops-mini recipients [OPTIONS] <FILE>

Options:
  -h, --help               Show this help
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)

Example:
  sops-mini recipients secrets.yaml
";

const SET: &str = "\
sops-mini set: set one value of an encrypted file, in place. The data key and the encryption rule of
the file are kept, as are comments and layout (YAML, TOML); missing maps on the way are created.

Usage: sops-mini set --key <PATH> (--value <VALUE> | --value-stdin) [OPTIONS] <FILE>

Options:
  -h, --help               Show this help
      --input-type <TYPE>  yaml, json or toml (default: from the file name)
      --json               The value is JSON (number, boolean, null, list, map), not a string
      --key <PATH>         Path of the value: a.b[0].c, or [\"a\"][\"b\"][0][\"c\"] like sops
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --value <VALUE>      The new value (a string, unless --json)
      --value-stdin        Read the new value from standard input (one final new line removed)

--value-stdin keeps a secret out of the shell history and of the process list.

Examples:
  printf %s 's3cret' | sops-mini set --key db.password --value-stdin secrets.yaml
  sops-mini set --key 'servers[0].port' --value 8080 --json secrets.yaml
  sops-mini set --key '[\"a.b\"][\"c\"]' --value x secrets.json
";

const UNSET: &str = "\
sops-mini unset: remove one value (a key of a map, or an item of a list) of an encrypted file, in
place. The data key and the encryption rule of the file are kept, as are comments and layout.

Usage: sops-mini unset --key <PATH> [OPTIONS] <FILE>

Options:
  -h, --help               Show this help
      --input-type <TYPE>  yaml, json or toml (default: from the file name)
      --key <PATH>         Path of the value: a.b[0].c, or [\"a\"][\"b\"][0][\"c\"] like sops
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)

Examples:
  sops-mini unset --key db.password secrets.yaml
  sops-mini unset --key 'servers[1]' secrets.yaml
";

/// Commands in the order of the full help.
const COMMANDS: [CommandName; 7] = [
    CommandName::Decrypt,
    CommandName::Edit,
    CommandName::Encrypt,
    CommandName::Recipients,
    CommandName::Set,
    CommandName::Unset,
    CommandName::UpdateKeys,
];

/// The full help: the general help, then the help of every command.
pub(crate) fn full() -> String {
    let mut text = GENERAL.to_owned();
    for command in COMMANDS {
        text.push_str(
            "\n----------------------------------------------------------------------\n\n",
        );
        text.push_str(of(command));
    }
    text
}

/// The help of a command.
pub(crate) fn of(command: CommandName) -> &'static str {
    match command {
        CommandName::Encrypt => ENCRYPT,
        CommandName::Decrypt => DECRYPT,
        CommandName::Edit => EDIT,
        CommandName::UpdateKeys => UPDATEKEYS,
        CommandName::Recipients => RECIPIENTS,
        CommandName::Set => SET,
        CommandName::Unset => UNSET,
    }
}
