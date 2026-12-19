# Plan: `sops-mini`

## Goal
**SOPS-compatible encryption of YAML, JSON and binary files with age (classic and post-quantum) and
OpenBao / Vault Transit keys**, as a library crate (`sops-mini`) and a command-line tool (`sops-mini-cli`, binary
`sops-mini`). Compatibility with `sops` is a hard requirement, in both directions. Scope and non-goals:
[README](../README.md); format details: [format.md](format.md).

## Next steps
- Move the repository to GitHub (the workflows in `.github/workflows/` are ready) and publish both crates
  on crates.io.

## Decisions taken
- Workspace with a library crate and a command-line crate, MPL-2.0.
- Crypto: RustCrypto (`ring` cannot use the 32-byte IV of `sops`).
- YAML: `yaml_serde` plus a text-preserving rewrite; comments kept and never encrypted.
- Keys: age classic and post-quantum, Vault Transit; mixed post-quantum / classic recipients refused by
  default.
- Formats: YAML, JSON and binary (sops-compatible), TOML (sops-mini extension); others detected and
  refused.
- Dates written with `std`, no `chrono` / `time`.
- Both crates follow crates.io conventions (complete metadata, docs.rs, SemVer, MSRV policy,
  `SECURITY.md`, Rust API Guidelines).
