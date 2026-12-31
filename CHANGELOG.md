# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.8] - 2026-12-31

### Changed

- Command line: `keygen` shows the whole key, secret key included, on standard output and no longer writes
  it to `sops/age/keys.txt`. The new option `--save` does, and shows only the public key, as before.
  `keygen FILE` still adds the key to `FILE`. Scripts that rely on the key being written need `--save`.

## [0.2.7] - 2026-12-28

### Changed

Aligned with sops 3.13.3:

- YAML: numbers with a leading zero, underscores or an upper-case prefix (`0644`, `1_000`, `0X1F`) are
  read as sops does: `0644` is the octal number 420, and `0864` the float 864. They were strings, and
  `sops` refused a file where one was left in clear (MAC mismatch). An encrypted `0644` is therefore
  decrypted as `420`, like with `sops`: write codes such as `01234` between quotes. Files written by
  earlier versions still open.
- YAML: dates and times (`2020-01-02`, `2020-01-02T03:04:05+02:00`) have the type `time` of `sops`. Without
  it, a file of `sops` with an encrypted date could not be opened, and `sops` refused a file where one was
  left in clear (MAC mismatch). An encrypted `2020-01-02` is therefore decrypted as
  `2020-01-02T00:00:00Z`, like with `sops`: write it between quotes to keep its text. sops-mini 0.2.6
  and earlier cannot open a file with such an encrypted date. Files written by earlier versions still open.
- YAML: a key that is not a string (`8080:`, `true:`, `2020-01-02:`) is refused when encrypting, as by `sops`, which
  could not open such a file: write it between quotes. Files that already have one still open.
- JSON: a key written twice in an object is kept twice. Only its last value was kept, and a file of `sops`
  with such a key was refused (MAC mismatch). `set` and `unset` refuse these documents.

### Fixed

- YAML: a decrypted string that looks like such a number or date is written between quotes, also by `set`.

Problems found by fuzzing (`cargo xtask fuzz`, new):

- YAML: a document whose first key is indented was encrypted into a file that could not be opened any
  more, its `sops` section being at the first column. It is now refused, before anything is written.
- YAML: a clear comment starting with `ENC[` was kept, then taken for an encrypted comment: the file could
  not be opened. It is now refused.
- YAML: a document starting with a byte order mark (written by some Windows editors) was refused, or
  gave an unreadable file. It is now read, and the mark is left out like in sops.
- Command line: `set` refuses a path so deep that the document could not be read any more.
- YAML: line breaks other than LF and CRLF (a carriage return alone, U+0085, U+2028, U+2029) outside a
  quoted string could leave in clear a key written after one of them in a comment, or give an unreadable
  file. They are now refused.
- YAML: a no-break space (or another Unicode space) at the end of a value was left out of the
  encrypted value, and stayed in clear after it. Such a file, written by an earlier version, only
  opens with that version.
- YAML: a block value (`|` or `>`) that ends a document without a final end of line got one more end of
  line. The value is now the one that sops reads.
- JSON: some numbers with 17 significant digits were read with a different last digit. The value
  changed, and a file written by sops with such a number in clear was refused (MAC mismatch).

### Security

- YAML: the values located in the text are compared with those read by the YAML parser. A document that
  the two read differently is refused, instead of being encrypted with a part of a value in clear or
  changed.

## [0.2.6] - 2026-12-28

### Added

- Command line: `keygen` creates an age key (post-quantum, or classic with `--classic`), adds it at the
  end of `sops/age/keys.txt` or of the file given, and shows its public key. The keys already in the
  file are kept, and its permissions are set to `0600` if needed. The `age` command-line tool no
  longer has to be installed on the system to create a key.

### Changed

- Dependencies updated: `ureq` 3.6.1, and the versions of `Cargo.lock` refreshed.

### Fixed

- Documentation links of the crate READMEs and of the command-line crate (`documentation`) pointed
  to a `master` branch: the branch is `main`.
- Changelog: links only to the tags that exist (`v0.2.2`, `v0.2.5`); the other versions were not
  tagged.

## [0.2.5] - 2026-12-19

### Changed

- Command line: `sops-mini --help` (or `-h`, or no argument) shows the list of the
  commands, then every option once, with the commands that take it, instead of the
  help of every command one after the other, which was long and repeated the common
  options. `sops-mini COMMAND --help` still shows the options, rules and examples of
  one command.

### Fixed

- JSON: a number above the range of 64-bit signed integers, left clear (`_unencrypted`), is written
  as a 64-bit float, as sops does, instead of exactly: the decrypted documents of sops-mini and sops
  are the same again.
- Command line: `set` on a YAML document holding only `---` failed (`not a map`).

## 0.2.4 - 2026-12-19

### Added
- Command line: `set` and `unset` change one value of an encrypted file in place: `--key` (`a.b[0].c`,
  or `["a"]["b"][0]["c"]` like sops), `--value` or `--value-stdin`, `--json` for a JSON value. The data
  key and the encryption rule of the file are kept, as are comments and layout (YAML, TOML); missing
  maps on the way are created.
- Command line: help of each command, with its options and examples: `sops-mini COMMAND --help`,
  `-h` or `sops-mini help COMMAND`. `sops-mini --help` shows the full help: the commands, then the
  help of every command.

### Changed
- Command line: an option that a command does not take is an error that points to the help of the
  command (for example `--config` with `decrypt` or `recipients`, `--allow-mixed-pq` with `decrypt`).

## 0.2.3 - 2026-12-19

### Added
- Command line: `updatekeys` takes several files, directories (searched recursively for sops files,
  skipping other files, `.git`, `target` and symbolic links) and quoted patterns
  (`'secrets/**/*.yaml'`). Every file is checked, and its new content computed, before any is written:
  the first problem stops the command, naming the file, and nothing is changed.

### Changed
- Command line: `updatekeys` computes the new content of a file (decryption, OpenBao / Vault calls)
  before asking for confirmation; error messages name the file.

## [0.2.2] - 2026-12-19

### Added
- Command line: `updatekeys --add-age`, `--rm-age`, `--add-vault-transit` and `--rm-vault-transit`
  (comma-separated, repeatable) add and remove recipients, starting from those of the file
  (`.sops.yaml` is not read). Removing an absent recipient, adding a present one or removing the last
  one is an error.
- Library: `rotate` encrypts the content of a file again for the given recipients, with a new data
  key (like `sops rotate`); `Recipients::without_age` and `Recipients::without_vault`.

### Changed
- Command line: `updatekeys` gives the file a new data key, and encrypts every value again, whenever
  it removes a recipient, so that a removed recipient who kept an old copy of the file cannot read
  later versions. Adding recipients still keeps the data key.

## 0.2.1 - 2026-12-19

### Added
- Command line: without `--age`, `--vault-transit` and `.sops.yaml`, `encrypt` and `edit` (new file)
  encrypt for the public key of the first age identity found (`SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE`,
  then `sops/age/keys.txt`), with a warning naming the source and the recipient. `updatekeys` never
  uses this default. The library is unchanged: recipients are always given explicitly.
- Command line: `-q` / `--quiet` hides warnings (errors are still shown).

### Changed
- Releases: a tag `vX.Y.Z` builds, tests and attaches the packages to the GitHub release; publishing
  to crates.io is a manual workflow, allowed only for a tag whose GitHub release exists and whose
  release workflow succeeded. Manual development builds are published as GitHub pre-releases
  (package version `X.Y.Z~dev.YYYYMMDD.SHA`, `cargo xtask dist --pre LABEL`), deleted after 7 days.

## 0.2.0 - 2026-12-19

First public release.

The 0.1.x series was an internal pre-release and was never published. 0.2.0 starts a new history
after a complete refactor of the code: its API is not compatible with 0.1.x.

### Added
- Library `sops-mini`: encryption, decryption and re-encryption (same data key, for editing) of
  files compatible with sops 3.13.3 in both directions, and update of their recipients.
- Formats: YAML (comments and layout preserved), JSON and binary files (default feature `json`); TOML
  as a sops-mini extension, not readable by sops (feature `toml`).
- Keys: age X25519 and post-quantum hybrid recipients (mixing both refused unless explicitly
  allowed); OpenBao / Vault Transit keys (feature `vault`), checked against OpenBao 2.7.4.
- Encryption rules: `unencrypted_suffix`, `encrypted_regex`, `unencrypted_regex` and
  `mac_only_encrypted`, applied as sops does.
- Explicit errors for what is out of scope: PGP, cloud KMS, Shamir key groups, dotenv and INI files.
- Command-line tool `sops-mini` (crate `sops-mini-cli`): `encrypt`, `decrypt`, `edit`, `updatekeys`
  and `recipients`; creation rules of `.sops.yaml`; keys looked up like sops (`SOPS_AGE_KEY`,
  `SOPS_AGE_KEY_FILE`, `sops/age/keys.txt`; `BAO_TOKEN`, `VAULT_TOKEN`, `~/.vault-token`).
- `.deb` and `.rpm` packages for Debian 13+ and RHEL 9+ (x86_64 and aarch64), with a man page and
  bash, zsh and fish completions, built by `cargo xtask dist` and attached to each GitHub release.

[Unreleased]: https://github.com/rgroux/sops-mini/compare/v0.2.8...HEAD
[0.2.8]: https://github.com/rgroux/sops-mini/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/rgroux/sops-mini/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/rgroux/sops-mini/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/rgroux/sops-mini/tree/v0.2.5
[0.2.2]: https://github.com/rgroux/sops-mini/tree/v0.2.2
