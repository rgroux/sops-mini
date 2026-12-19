# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1] - 2026-12-19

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

## [0.2.0] - 2026-12-19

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

[Unreleased]: https://github.com/rgroux/sops-mini/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/rgroux/sops-mini/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/rgroux/sops-mini/releases/tag/v0.2.0
