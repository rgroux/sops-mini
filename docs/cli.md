# Command-line tool `sops-mini`

`sops-mini` replaces the `sops` command for the scope of sops-mini: YAML, JSON and binary
(sops-compatible) and TOML (sops-mini extension) files, age and OpenBao / Vault Transit keys. Like
sops, a file whose name does not end with `.yaml`, `.yml`, `.json`, `.toml`, `.env` or `.ini` is a
binary file: its whole content is encrypted as one value.

## Installation
```sh
cargo install sops-mini-cli                                   # crates.io
cargo install --git https://github.com/rgroux/sops-mini.git --tag v0.2.1 sops-mini-cli
```
Packages for Debian 13+ (`.deb`) and RHEL 9+ / Rocky Linux / AlmaLinux (`.rpm`), x86_64 and aarch64, are
attached to each [GitHub release](https://github.com/rgroux/sops-mini/releases), with their
`SHA256SUMS`. They install a static binary, the man page (`man sops-mini`) and the bash, zsh and fish
completions:
```sh
sudo apt install ./sops-mini_0.2.1-1_amd64.deb     # Debian
sudo dnf install ./sops-mini-0.2.1-1.x86_64.rpm    # RHEL, Rocky Linux, AlmaLinux
```

## Commands
| Command | Does |
|---------|------|
| `sops-mini encrypt FILE` | Encrypts a clear file (standard output, or `-i` in place) |
| `sops-mini decrypt FILE` | Decrypts a file (standard output, or `-i` in place) |
| `sops-mini edit FILE` | Opens the clear content in the editor and encrypts it back with the same data key; creates the file if missing |
| `sops-mini updatekeys FILE` | Sets the recipients from `.sops.yaml` (or `--age` / `--vault-transit`), after confirmation |
| `sops-mini recipients FILE` | Lists the recipients, one per line |

`FILE` may be `-` for standard input, with `--input-type`.

## Options
| Option | Meaning |
|--------|---------|
| `--age KEYS` | age recipients, comma-separated, repeatable (`age1…`, `age1pq1…`) |
| `--allow-mixed-pq` | Allow post-quantum and classic age recipients in one file |
| `--config FILE` | `.sops.yaml` to use |
| `--encrypted-regex REGEX` | New files (encrypt, edit): encrypt only the values with a key matching `REGEX` |
| `-h`, `--help` | Show the help (also shown when `sops-mini` runs without arguments) |
| `-i`, `--in-place` | Write the result to `FILE` (encrypt, decrypt) |
| `--input-type yaml\|json\|toml\|binary` | Format, when it cannot be taken from the file name |
| `--output-type yaml\|json\|toml\|binary` | Must be the input format (no conversion) |
| `-q`, `--quiet` | Do not show warnings (errors are still shown) |
| `--unencrypted-regex REGEX` | New files (encrypt, edit): leave clear the values with a key matching `REGEX` |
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

## Editor
`edit` runs `$SOPS_EDITOR`, else `$EDITOR`, else `vi`; the variable may contain arguments
(`code --wait`). The clear content is written to a file in a private temporary directory (mode `0700`
on Unix), overwritten with zeros and removed afterwards. An unchanged file is not rewritten.

## Differences with `sops`
- Only the commands above; no `rotate`, `exec-env`, `publish`, `keyservice`, `filestatus`.
- Comments are kept in clear (sops would encrypt them).
- No conversion between formats; dotenv and INI files are refused.
- `.toml` files are TOML documents (sops would treat them as binary files).
- Files are written atomically (temporary file and rename); permissions of existing files are kept, new
  files are created readable by their owner only.
