//! Help texts: the general help (`--help`, or no argument: the commands, then every option once) and
//! the help of one command (`sops-mini <COMMAND> --help`, or `sops-mini help <COMMAND>`).

use crate::args::CommandName;

/// General help: the commands, then every option once, with the commands that take it.
pub(crate) const GENERAL: &str = "\
sops-mini: SOPS-compatible encryption of YAML, JSON and binary files with age and OpenBao / Vault
Transit keys. TOML files are also supported (sops-mini extension, not readable by sops). Like sops, files
whose name is not .yaml, .yml, .json, .toml, .env or .ini are binary files.

Usage: sops-mini <COMMAND> [OPTIONS] <FILE>
       sops-mini keygen [OPTIONS] [FILE]
       sops-mini help <COMMAND>
Without arguments, sops-mini shows this help.

Commands:
  decrypt     Decrypt a file
  edit        Edit a file in $SOPS_EDITOR / $EDITOR (creates it if missing)
  encrypt     Encrypt a clear file
  keygen      Create an age key, shown or added to a key file
  recipients  List the recipients of a file
  set         Set one value of a file, in place
  unset       Remove one value of a file, in place
  updatekeys  Set the recipients of a file from .sops.yaml, or add and remove some

Options (each command takes only its own: see `sops-mini <COMMAND> --help`):
      --add-age <KEYS>     updatekeys: add age recipients to those of the file
      --add-vault-transit <URIS>
                           updatekeys: add OpenBao / Vault Transit keys to those of the file
      --age <KEYS>         encrypt, edit, updatekeys: age recipients, comma-separated
      --allow-mixed-pq     encrypt, edit, updatekeys: allow post-quantum and classic age recipients
      --classic            keygen: a classic key (age1…) instead of a post-quantum one
      --config <FILE>      encrypt, edit, updatekeys: .sops.yaml to use (default: searched upwards)
      --encrypted-regex <REGEX>
                           encrypt, edit: encrypt only the values with a key matching REGEX
  -h, --help               Show this help; with a command, the help of that command
  -i, --in-place           encrypt, decrypt: write the result to FILE instead of standard output
      --input-type <TYPE>  yaml, json, toml or binary (default: from the file name)
      --json               set: the value is JSON (number, boolean, null, list, map), not a string
      --key <PATH>         set, unset: path of the value (a.b[0].c, or [\"a\"][\"b\"][0][\"c\"])
      --output-type <TYPE> Same as the input type (no conversion between formats)
  -q, --quiet              Do not show warnings (errors are still shown)
      --rm-age <KEYS>      updatekeys: remove age recipients from the file
      --rm-vault-transit <URIS>
                           updatekeys: remove OpenBao / Vault Transit keys from the file
      --save               keygen: add the key to your key file instead of showing it
      --unencrypted-regex <REGEX>
                           encrypt, edit: leave clear the values with a key matching REGEX
      --value <VALUE>      set: the new value (a string, unless --json)
      --value-stdin        set: read the new value from standard input
      --vault-transit <URIS>
                           encrypt, edit, updatekeys: OpenBao / Vault Transit keys, comma-separated
  -V, --version            Show the version
  -y, --yes                updatekeys: do not ask for confirmation

Keys: age identities from SOPS_AGE_KEY, SOPS_AGE_KEY_FILE and the user configuration
(sops/age/keys.txt); OpenBao / Vault token from BAO_TOKEN, VAULT_TOKEN or ~/.vault-token.
`sops-mini <COMMAND> --help` shows the options, rules and examples of one command.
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

const KEYGEN: &str = "\
sops-mini keygen: create an age key (post-quantum, like age-keygen). It is shown on standard output, secret
key included, and saved nowhere. With --save or FILE, it is added at the end of a key file instead, and
only the public key, to give to those who encrypt for you, is shown.

Usage: sops-mini keygen [OPTIONS] [FILE]

Options:
      --classic            Create a classic key (X25519, age1…) instead of a post-quantum one
  -h, --help               Show this help
  -q, --quiet              Do not show warnings (errors are still shown)
      --save               Add the key to your key file, sops/age/keys.txt in the user configuration
                           directory (~/.config on Linux), which the other commands read

FILE is another key file to add the key to, with or without --save. The key file is created if missing.
The keys it already holds are kept, and the first one stays the default recipient of new files. Its
permissions are set to 0600 if needed, with a warning. A file with anything but age keys and comments
is refused.

A file cannot mix post-quantum and classic recipients (see --allow-mixed-pq): use --classic if the
other recipients have classic keys.

Examples:
  sops-mini keygen
  sops-mini keygen --save
  sops-mini keygen --classic my-keys.txt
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

/// The help of a command.
pub(crate) fn of(command: CommandName) -> &'static str {
    match command {
        CommandName::Encrypt => ENCRYPT,
        CommandName::Decrypt => DECRYPT,
        CommandName::Edit => EDIT,
        CommandName::Keygen => KEYGEN,
        CommandName::UpdateKeys => UPDATEKEYS,
        CommandName::Recipients => RECIPIENTS,
        CommandName::Set => SET,
        CommandName::Unset => UNSET,
    }
}
