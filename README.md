# sops-mini

**SOPS-compatible encryption of YAML, JSON and binary files, with age (classic and post-quantum) and
OpenBao / Vault Transit keys only.**

`sops-mini` is a Rust library and a command-line tool covering a deliberately reduced part of
[SOPS](https://github.com/getsops/sops). Within that scope it is fully compatible with `sops` in both
directions: files written by `sops` are read by `sops-mini`, files written by `sops-mini` are read and
edited by `sops`.

Library and command-line tool, YAML, JSON, binary and TOML, age (classic and post-quantum) and
OpenBao / Vault Transit keys; checked against sops 3.13.3 and OpenBao 2.7.4.

## Scope
- Formats: YAML, JSON and binary files (sops-compatible, JSON and binary through the default feature
  `json`); TOML as a sops-mini extension (feature `toml`, **not readable by `sops`**).
- Keys: age X25519 (`age1…`) and post-quantum hybrid (`age1pq1…`); OpenBao / Vault Transit (feature
  `vault`).
- Encryption rules: `unencrypted_suffix` (default `_unencrypted`), `encrypted_regex`,
  `unencrypted_regex`, `mac_only_encrypted`, as sops applies them.
- Comments (YAML, TOML) are preserved and never encrypted.

## Non-goals
PGP, AWS / GCP / Azure KMS, Shamir key groups, dotenv / INI formats, the `encrypted_suffix` and
comment rules. They are detected and refused with an explicit error.

## Crates
- [`sops-mini`](crates/sops-mini): the library.
- [`sops-mini-cli`](crates/sops-mini-cli): the `sops-mini` command.

## Documentation
- [How the keys work: age and OpenBao / Vault](docs/keys.md)
- [File format](docs/format.md)
- [Command-line tool](docs/cli.md)
- [Using the crate in a project](docs/integration.md)
- [Security](docs/security.md) and [reporting a vulnerability](SECURITY.md)
- [Development](docs/development.md)
- [Contributing](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md)
- [Design plan](docs/plan.md)

## License
[MPL-2.0](LICENSE)
