# xtask

Development tasks of the sops-mini workspace ([cargo xtask](https://github.com/matklad/cargo-xtask)),
the same on a workstation and in CI. Standard library only; it starts `cargo`, `rustup`, `rustfmt`,
`cargo-deny`, `cargo-llvm-cov`, `cargo-fuzz` and `cargo upgrade`. Never published.

## Tasks
`cargo xtask` (or `cargo xtask help`) lists them.

| Task | What it does | Options |
|---|---|---|
| `verify` | fmt check, clippy `-D warnings`, tests and docs (`-D warnings`) for the workspace with every feature, then clippy and tests of the library alone without optional features | |
| `e2e` | The end-to-end tests alone: the `tests/e2e.rs` target of every crate; the interoperability tests among them run too when a `sops` binary is found (the OpenBao one only with `BAO_ADDR` / `BAO_TOKEN`, or `VAULT_*`) | test name filter, `--nocapture`, `--sops=PATH` (default `$SOPS_BIN`, then `PATH`), `--no-interop` |
| `interop` | Interoperability tests (`#[ignore]`) with the `sops` binary and an OpenBao / Vault server with a Transit key `transit/keys/sops`: the one of `BAO_ADDR` / `BAO_TOKEN` (or `VAULT_*`) when set, else a temporary `bao server -dev` (free local port, throwaway token, stopped at the end even on failure or Ctrl-C, log in `target/openbao-dev.log`) when a `bao` binary is found, else the OpenBao / Vault test is skipped with a warning | `--sops PATH`, `--bao PATH` (defaults `$SOPS_BIN` / `$BAO_BIN`, then `PATH`) |
| `fuzz` | The fuzz targets of `fuzz/` with cargo-fuzz, one after the other (see [Fuzzing](../docs/development.md#fuzzing)); fails if an input breaks a check, and says how to replay it | `decrypt`, `round_trip`, `edit` (default: all), `--time=SECONDS` (per target, default 60), `--replay=FILE` (one input, one target), `--asan` (address sanitizer, needs a nightly toolchain), `--local-tools` |
| `deny` | cargo-deny with `xtask/deny.toml`: licenses, RustSec advisories (what `cargo audit` reports), bans, sources. Ignored advisories are listed as warnings; an ignore, skip, license or source entry that no longer matches anything is an error | `licenses`, `advisories`, `bans`, `sources`, `--local-tools` |
| `outdated` | The dependencies of the manifests (`Cargo.toml`) that have a newer version, semver-incompatible ones included (`cargo upgrade --dry-run --incompatible allow`): listed, and an error. The updates of `Cargo.lock` alone (`cargo update --dry-run`) are listed for information. Nothing is written | `--local-tools` |
| `publish-check` | `cargo package` of the published crates for crates.io, built from their packages as `cargo publish` would | `--allow-dirty` |
| `dist` | `.deb` and `.rpm` packages of `sops-mini` (static musl binary cross-built with cargo-zigbuild, profile `release-lto`) for x86_64 and aarch64, with `SHA256SUMS`, in `target/dist/` | `--arch x86_64\|aarch64` (default: both), `--pre LABEL` (pre-release: package version `X.Y.Z~LABEL`), `--local-tools` |
| `coverage` | Test coverage with cargo-llvm-cov: total and least covered files, `target/coverage/summary.txt`, HTML report with `--html`; the interoperability tests are included when a `sops` binary is found (the OpenBao / Vault one as for `interop`) | `--html`, `--lowest N`, `--local-tools`, `--sops PATH`, `--no-interop` |
| `tools` | Checks every tool the tasks need and installs the missing ones: rustfmt, clippy, llvm-tools (rustup components), cargo-deny, cargo-llvm-cov, cargo-fuzz, cargo-edit, the `dist` tools and Zig | `--local-tools` |

`--local-tools` ignores tools installed on the system and uses / installs the ones in `.tools/`.

## Tools
Resolved **system first, then `.tools/`** at the workspace root (git-ignored, no root rights, nothing
written to `$HOME`), always with `cargo install` or `rustup` (Zig: pinned download, see below):

| Tool | Used by | Default version |
|---|---|---|
| `cargo-deny` | `deny` | 0.22.3 |
| `cargo-llvm-cov` | `coverage` | 0.9.4 |
| `cargo-fuzz` | `fuzz` | 0.13.2 (needs a C++ compiler to build the targets) |
| `cargo-upgrade` (crate `cargo-edit`) | `outdated` | 0.13.14 |
| `cargo-zigbuild`, `cargo-deb`, `cargo-generate-rpm` | `dist` | 0.25.1, 3.8.0, 0.21.1 |
| `zig` | `dist` (through cargo-zigbuild) | 0.17.1, downloaded into `.tools/zig/` from the official `ziglang` wheel (Python package index), SHA-256 checked; needs `python3` (standard library) for the download |
| `llvm-cov`, `llvm-profdata` | `coverage` | `LLVM_COV` / `LLVM_PROFDATA`, else `rustup component add llvm-tools` |

A newer tool already on the system is accepted. To start from scratch, delete `.tools/`.

## Settings
Written as constants next to the code that uses them:

| Setting | Value | Where |
|---|---|---|
| library also checked and tested without optional features | `sops-mini` | `tasks/verify.rs` |
| cargo-deny configuration | `xtask/deny.toml` | `tasks/deny.rs` |
| files left out of the coverage | `fuzz`, `xtask` and `tests` directories, `*tests.rs`, `test_support.rs` | `tasks/coverage.rs` |
| tool versions, install directory | see [Tools](#tools), `.tools` | `toolchain/cargo_tools.rs` |

## Layout
```
src/main.rs       entry point
src/task.rs       task definition, arguments, runner (help, errors)
src/util.rs       workspace root, cargo command, command execution
src/toolchain/    rustup components, LLVM tools, cargo tools (system first, then .tools/)
src/tasks/        one file per task, registered in tasks/mod.rs
deny.toml         cargo-deny configuration
```
