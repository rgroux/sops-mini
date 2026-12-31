# Command-line tool `sops-mini`

`sops-mini` replaces the `sops` command for the scope of sops-mini: YAML, JSON and binary
(sops-compatible) and TOML (sops-mini extension) files, age and OpenBao / Vault Transit keys. Like
sops, a file whose name does not end with `.yaml`, `.yml`, `.json`, `.toml`, `.env` or `.ini` is a
binary file: its whole content is encrypted as one value.

## Installation
```sh
cargo install sops-mini-cli                                   # crates.io
cargo install --git https://github.com/rgroux/sops-mini.git --tag v0.2.7 sops-mini-cli
```
Packages for Debian 13+ (`.deb`) and RHEL 9+ / Rocky Linux / AlmaLinux (`.rpm`), x86_64 and aarch64, are
attached to each [GitHub release](https://github.com/rgroux/sops-mini/releases), with their
`SHA256SUMS`. They install a static binary, the man page (`man sops-mini`) and the bash, zsh and fish
completions:
```sh
sudo apt install ./sops-mini_0.2.7-1_amd64.deb     # Debian
sudo dnf install ./sops-mini-0.2.7-1.x86_64.rpm    # RHEL, Rocky Linux, AlmaLinux
```

## Commands
| Command | Does |
|---------|------|
| `sops-mini encrypt FILE` | Encrypts a clear file (standard output, or `-i` in place) |
| `sops-mini decrypt FILE` | Decrypts a file (standard output, or `-i` in place) |
| `sops-mini edit FILE` | Opens the clear content in the editor and encrypts it back with the same data key; creates the file if missing |
| `sops-mini keygen [FILE]` | Creates an age key, shown on standard output or added to a key file (`--save` or `FILE`); see [Creating an age key](#creating-an-age-key) |
| `sops-mini updatekeys FILE` | Sets the recipients from `.sops.yaml` (or `--age` / `--vault-transit`), or adds and removes some (`--add-*`, `--rm-*`), after confirmation; see [Changing the recipients of a file](#changing-the-recipients-of-a-file) |
| `sops-mini recipients FILE` | Lists the recipients, one per line |
| `sops-mini set --key PATH --value VALUE FILE` | Sets one value in place; see [Setting and removing one value](#setting-and-removing-one-value) |
| `sops-mini unset --key PATH FILE` | Removes one value in place |

`FILE` may be `-` for standard input, with `--input-type` (except for `keygen`).

## Options
Each command takes only its own options (`sops-mini COMMAND --help` lists them); another option is an
error.

| Option | Meaning |
|--------|---------|
| `--add-age KEYS` | `updatekeys`: add age recipients to those of the file (comma-separated, repeatable) |
| `--add-vault-transit URIS` | `updatekeys`: add OpenBao / Vault Transit keys to those of the file |
| `--age KEYS` | age recipients, comma-separated, repeatable (`age1…`, `age1pq1…`) |
| `--allow-mixed-pq` | Allow post-quantum and classic age recipients in one file |
| `--classic` | `keygen`: create a classic key (`age1…`) instead of a post-quantum one (`age1pq1…`) |
| `--config FILE` | `.sops.yaml` to use |
| `--encrypted-regex REGEX` | New files (encrypt, edit): encrypt only the values with a key matching `REGEX` |
| `-h`, `--help` | Show the help: the commands, then every option once (also shown when `sops-mini` runs without arguments); with a command, `sops-mini COMMAND --help` or `sops-mini help COMMAND`, the help of the command: its options and examples |
| `-i`, `--in-place` | Write the result to `FILE` (encrypt, decrypt) |
| `--json` | `set`: the value is JSON (number, boolean, null, list, map), not a string |
| `--key PATH` | `set`, `unset`: path of the value, `a.b[0].c` or `["a"]["b"][0]["c"]` |
| `--input-type yaml\|json\|toml\|binary` | Format, when it cannot be taken from the file name |
| `--output-type yaml\|json\|toml\|binary` | Must be the input format (no conversion) |
| `-q`, `--quiet` | Do not show warnings (errors are still shown) |
| `--rm-age KEYS` | `updatekeys`: remove age recipients from the file (comma-separated, repeatable) |
| `--rm-vault-transit URIS` | `updatekeys`: remove OpenBao / Vault Transit keys from the file |
| `--save` | `keygen`: add the key to `sops/age/keys.txt` instead of showing it |
| `--unencrypted-regex REGEX` | New files (encrypt, edit): leave clear the values with a key matching `REGEX` |
| `--value VALUE` | `set`: the new value (a string, unless `--json`) |
| `--value-stdin` | `set`: read the new value from standard input (one final new line removed) |
| `--vault-transit URIS` | OpenBao / Vault Transit keys, comma-separated: `https://openbao:8200/v1/<engine>/keys/<key>` |
| `-V`, `--version` | Show the version |
| `-y`, `--yes` | `updatekeys` without confirmation |

Exit codes: `0` success, `1` the command failed, `2` invalid arguments.

## Keys
Looked up like sops, all sources together:
- age identities: `SOPS_AGE_KEY` (keys separated by spaces or new lines), `SOPS_AGE_KEY_FILE`, and
  `sops/age/keys.txt` in the user configuration directory (`$XDG_CONFIG_HOME` or `~/.config` on Linux,
  `~/Library/Application Support` on macOS, `%AppData%` on Windows);
- OpenBao / Vault token: `BAO_TOKEN`, else `VAULT_TOKEN`, else `~/.vault-token` (written by `bao login`
  as well as `vault login`). TLS uses the system trust store.

### Creating an age key
`keygen` creates an age key; `age-keygen` is not needed:
```sh
sops-mini keygen                          # shown on standard output, saved nowhere
sops-mini keygen --save                   # added to sops/age/keys.txt, which every command reads
sops-mini keygen --classic my-keys.txt    # a classic key, added to another file
```
- Without `--save` and `FILE`, the whole key is shown in the layout of a key file: the public key in a
  comment, then the secret key. A warning on stderr reminds that it is not saved (`-q` hides it). The
  secret key may stay in the history of the terminal or in the log of a CI job.
- With `--save` or `FILE`, only the public key is shown. `--save FILE` is the same as `FILE`. Prefer
  `FILE` to a redirection (`> my-keys.txt`), which replaces the file and may let others read it.
- The key is post-quantum (`age1pq1…`), as with `age-keygen`; `--classic` creates an X25519 key
  (`age1…`). A file cannot mix both kinds of recipients without `--allow-mixed-pq`: use `--classic` when
  the other recipients have classic keys.
- The key file and its directory are created if missing. In an existing file, the key is added at the end:
  the keys before it are kept, and the first one stays the [default recipient](#default-recipient).
- The permissions of the file are set to `0600` if they are different, with a warning (Unix). If others
  could read the file, consider that its keys are known, and replace them.
- A file that holds anything but age keys and comments is refused, and nothing is written.
- `--save` without `FILE` always writes to `sops/age/keys.txt`, even if `SOPS_AGE_KEY_FILE` is set.

## Recipients of new files: `.sops.yaml`
Without `--age` / `--vault-transit`, `encrypt` and `edit` (new file) use the first matching
creation rule of `.sops.yaml`, searched from the current directory upwards:
```yaml
creation_rules:
  - path_regex: secrets/prod/.*\.yaml$
    age: age1…,age1…
  - path_regex: \.toml$
    hc_vault_transit_uri: https://openbao.example.org:8200/v1/transit/keys/sops
  - age:
      - age1pq1…
```
`path_regex` is tried on the path relative to the directory of `.sops.yaml` and on the path as given.
Supported fields: `path_regex`, `age`, `hc_vault_transit_uri` (the name sops gives it), and one encryption rule:
`unencrypted_suffix: _unencrypted`, `encrypted_regex` or `unencrypted_regex` (see
[Encryption rules](format.md#encryption-rules)). The rule applies to new files whose recipients come
from `.sops.yaml`; `--encrypted-regex` / `--unencrypted-regex` win over it. Other key services and
encryption rules are refused (the file would not be encrypted as asked).

### Default recipient
Without `--age`, `--vault-transit` and `.sops.yaml` (no `--config` and none found), `encrypt` and
`edit` (new file) encrypt for the public key of the first age identity found, in the order of
[Keys](#keys): `SOPS_AGE_KEY`, then `SOPS_AGE_KEY_FILE`, then `sops/age/keys.txt`. A warning on stderr
names the source and the recipient; `-q` / `--quiet` hides it:
```text
warning: no recipient given (--age, --vault-transit or .sops.yaml): encrypting for the first age key of /home/me/.config/sops/age/keys.txt, age1…
```
`updatekeys` never uses this default: it needs `.sops.yaml`. The library has no default recipient;
recipients are always given explicitly.

## Changing the recipients of a file
`updatekeys` sets the recipients of a file to those of `.sops.yaml` (or of `--age` /
`--vault-transit`). With `--add-age`, `--rm-age`, `--add-vault-transit` and `--rm-vault-transit`, it
starts from the recipients of the file instead, and `.sops.yaml` is not read:
```sh
sops-mini updatekeys --add-age age1new… secrets.yaml
sops-mini updatekeys --rm-age age1old… secrets.yaml
sops-mini updatekeys --add-age age1pq1… --rm-age age1old… --allow-mixed-pq secrets.yaml
```
The change is shown and confirmed (`-y` skips the question). Removing a recipient that the file does not
have, adding one that it already has, or removing the last one is an error; `--allow-mixed-pq` applies to
the resulting list. These options cannot be mixed with `--age`, `--vault-transit` or `--config`.

**Removing a recipient gives the file a new data key** (in both modes): every value is encrypted again.
Without that, a removed recipient who kept an old copy of the file (a backup, the history of a
repository) would still hold the data key, and so read the values of every later version. With it, that
old copy is all they can read. Adding recipients keeps the data key and the encrypted values.

### Several files, directories and patterns
`updatekeys` takes several paths, in both modes:
```sh
sops-mini updatekeys --rm-age age1old… secrets/               # every sops file of the directory
sops-mini updatekeys --rm-age age1old… 'secrets/**/*.yaml'    # a pattern, quoted
sops-mini updatekeys --add-age age1new… a.yaml b.json          # several files
```
- A directory is searched recursively for sops files (YAML, JSON and TOML documents with a valid `sops`
  section, and sops binary files). Other files are skipped, as are `.git` and `target` directories and
  symbolic links; `.gitignore` is not read.
- A pattern (`*`, `?`, and `**` for any number of directories) is quoted so that the shell does not
  expand it. Every file it matches must be a sops file, as must every file given by name.
- Each file is checked, and its new content computed, before any file is written: decryption and MAC,
  recipients to add or remove, the last recipient, the post-quantum rule, OpenBao / Vault keys. The
  first problem stops the command, naming the file, and nothing is changed.
- The changes of every file are shown and confirmed once (`-y` skips the question). Files are then
  written one by one, atomically; if a write fails, the files already updated and those left are listed.
- The format comes from each file name: `--input-type` only applies to a single file.

## Setting and removing one value
`set` and `unset` change one value of an encrypted file in place, without an editor:
```sh
printf %s 's3cret' | sops-mini set --key db.password --value-stdin secrets.yaml
sops-mini set --key 'servers[0].port' --value 8080 --json secrets.yaml
sops-mini set --key '["a.b"]["c"]' --value x secrets.json
sops-mini unset --key db.password secrets.yaml
```
- `--key` is a path from the root: keys separated by dots, list indexes in brackets (`a.b[0].c`), or the
  syntax of sops (`["a"]["b"][0]["c"]`) for keys holding dots or brackets.
- The value is a string, or JSON with `--json`. Prefer `--value-stdin` for secrets: `--value` stays in
  the shell history and is visible in the process list.
- Missing maps on the way are created; a path that crosses a value which is not a map (or not a list,
  for an index) is an error, as is an index past the end of a list. `unset` of the last key of a map
  leaves `{}`.
- The data key and the encryption rule of the file are kept: a key ending with `_unencrypted` stays in
  clear. Comments and layout are kept (YAML and TOML); in YAML, only the lines of the changed entry are
  written again. JSON files are written in the layout of sops-mini, as always.
- Binary files hold one value: use `edit`.

## Editor
`edit` runs `$SOPS_EDITOR`, else `$EDITOR`, else `vi`; the variable may contain arguments
(`code --wait`). The clear content is written to a file in a private temporary directory (mode `0700`
on Unix), overwritten with zeros and removed afterwards. An unchanged file is not rewritten.

## Differences with `sops`
- Only the commands above; no `rotate`, `exec-env`, `publish`, `keyservice`, `filestatus`, nor
  `decrypt --extract` (use `decrypt` and a YAML or JSON tool). `updatekeys`
  gives the file a new data key when it removes a recipient (sops keeps it until `sops rotate`).
- Comments are kept in clear (sops would encrypt them).
- No conversion between formats; dotenv and INI files are refused.
- `.toml` files are TOML documents (sops would treat them as binary files).
- Files are written atomically (temporary file and rename); permissions of existing files are kept, new
  files are created readable by their owner only.
