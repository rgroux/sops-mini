# Development

## Requirements
- Rust through `rustup`: `rust-toolchain.toml` selects the stable toolchain with `rustfmt` and `clippy`.
- MSRV: **1.89** (`rust-version` in `Cargo.toml`), checked by CI.
- The `vault` feature builds `aws-lc-rs` (through rustls): a C compiler is needed.
- Optional: `sops`, `age-keygen` and `bao` (OpenBao) to regenerate the reference files and run interoperability
  tests.

## Commands
Every check goes through `cargo xtask` (see [xtask/README.md](../xtask/README.md)); the CI runs the same
tasks:
```sh
cargo xtask verify          # fmt, clippy, tests, docs: workspace, then the library alone
cargo xtask e2e             # end-to-end tests only (with the sops interop tests when sops is found)
cargo xtask fuzz            # fuzzing with cargo-fuzz, 60 s per target (stable toolchain)
cargo xtask deny            # licenses, RustSec advisories, bans, sources (xtask/deny.toml)
cargo xtask outdated        # dependencies of the manifests with a newer version (writes nothing)
cargo xtask publish-check   # packages built as cargo publish would
cargo xtask coverage --html # test coverage
cargo xtask dist            # .deb and .rpm packages (x86_64, aarch64) in target/dist/
cargo xtask tools           # installs the missing tools into .tools/
```

Tests:
- unit tests, next to each module in `*_tests.rs` files;
- end-to-end tests of the library (`crates/sops-mini/tests/e2e/`) and of the binary
  (`crates/sops-mini-cli/tests/e2e/`), one test per file;
- property tests: encryption round trips and robustness (`decrypt_never_panics`); run longer with
  `PROPTEST_CASES=300000 cargo test --release -p sops-mini --all-features --test e2e never_panics`;
- fuzz targets (`tests/fuzz/`, see [Fuzzing](#fuzzing)): their seeds and the inputs that once failed are
  replayed by `cargo test`;
- the library alone, without optional features, is checked by `cargo xtask verify` (in the workspace, the
  command-line crate enables every feature).

Coverage counts the code run by the tests, including the `sops-mini` binary started by the CLI
end-to-end tests: their helper clears the environment of the binary but keeps `LLVM_PROFILE_FILE`, where
the instrumented binary writes its profile. The interop tests (sops, OpenBao / Vault) are ignored by default and
not counted.

Interoperability tests need external tools; they are marked `#[ignore]` and run with:
```sh
cargo xtask interop --sops /path/to/sops
```
With `bao` (OpenBao) on `PATH` (or `--bao PATH`, `BAO_BIN`), the task starts a temporary
`bao server -dev` on a free local port, enables Transit, creates the key `sops`, runs the tests and stops
the server, also after a failure or Ctrl-C. To use a server of your own instead, set `BAO_ADDR` and
`BAO_TOKEN` (a Vault server works the same way, with `VAULT_ADDR` / `VAULT_TOKEN`); it needs
`bao secrets enable transit && bao write -f transit/keys/sops`. Without a server nor `bao`, the OpenBao /
Vault test is skipped with a warning. The fake Transit server of the reference files can stand in for a
real one: `python3 crates/sops-mini/tests/sops_reference/vault_mock.py 8300 <token>`, with
`BAO_ADDR=http://127.0.0.1:8300`.

## Fuzzing
`cargo xtask fuzz` runs the targets of `tests/fuzz/` with cargo-fuzz: libFuzzer changes the inputs, guided by
the code they reach. It needs a C++ compiler, and the stable toolchain is enough. What each target
checks, besides the absence of panics and hangs:

| Target | Input | Checks |
|---|---|---|
| `decrypt` | an encrypted file, modified | no modified file is accepted: one that opens holds the values of a genuine file |
| `round_trip` | a clear document | no value is left in clear, the structure is kept, decryption gives the same values, also after a rotation of the data key |
| `edit` | a key path, a value, a clear document | `set` and `unset` change that value and nothing else |

The clear documents are compared with the parsers of YAML, JSON and TOML, not with sops-mini itself.

```sh
cargo xtask fuzz                                   # every target, 60 s each
cargo xtask fuzz decrypt --time=3600               # one target, one hour
cargo xtask fuzz round_trip --replay=FILE          # one input again
cargo xtask fuzz --asan                            # with the address sanitizer (nightly toolchain)
```
The inputs found are kept in `tests/fuzz/corpus/` and the next run starts from them; an input that fails is
written to `tests/fuzz/artifacts/` (both git-ignored). Once the bug is fixed, copy that input into
`tests/fuzz/regressions/<target>/`, reduced and with a name that says what it is: `cargo test`, and so
`cargo xtask verify`, replays that directory.

`tests/fuzz/` is a crate of the workspace, never published, without the `vault` feature: a modified file must
not start a request. libFuzzer is only compiled by cargo-fuzz (`cfg(fuzzing)`).

## Source organization
- `crates/sops-mini/src/`: one folder per function (`format`, `yaml`, `json`, `binary`, `toml`, `crypto`,
  `keys`, `tree`), short files, no duplicated code.
- Unit tests in a separate file next to the module they test.
- End-to-end tests: `tests/e2e.rs` is the orchestrator, one test per file under `tests/e2e/`.
- Reference files written by `sops`: `tests/sops_reference/`; test-only keys: `tests/keys/`.

## Coding rules
- Code, identifiers, comments and documentation in English.
- Lints are set in the workspace `Cargo.toml`: `unsafe_code` forbidden, `clippy::pedantic`, `unwrap`,
  `expect` and `panic` denied outside tests, every public item documented. Warnings are fixed, not
  silenced.
- Public API follows the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/): error type
  implementing `std::error::Error`, `#[non_exhaustive]` on public enums and option structs, `Debug` on
  every public type (redacted for secrets).
- Every new dependency is justified in the pull request and accepted by `cargo xtask deny`.

## Versioning and release
- [Semantic Versioning](https://semver.org); `CHANGELOG.md` updated in every change; the version is bumped
  in the workspace `Cargo.toml` (both crates share it).
- Raising the MSRV is a minor version change.
- The Gitea pipeline only runs the checks; releases are made on GitHub, in three workflows:

| Workflow | Trigger | Does |
|---|---|---|
| `release.yml` | push of a tag `vX.Y.Z` | checks that the tag matches the version, `cargo xtask verify`, builds and tests the packages (`packages.yml`), creates the GitHub release with the packages and their `SHA256SUMS` |
| `publish-crates.yml` | manual ("Run workflow"), input: the tag | refuses unless the tag exists, its GitHub release exists and is a full release (not a draft nor a pre-release) and `release.yml` succeeded for that tag; then, in the `crates-io` environment, `cargo publish --workspace` on the tag commit (`sops-mini`, then `sops-mini-cli`) |
| `dev-release.yml` | manual, on any branch | `cargo xtask verify`, packages with the version `X.Y.Z~dev.YYYYMMDD.SHA` (sorted before `X.Y.Z` by apt and dnf), tested, published as the GitHub pre-release `dev-YYYYMMDD-SHA`; never on crates.io |
| `dev-cleanup.yml` | every night, or manual | deletes the `dev-*` pre-releases older than 7 days, with their tags |

  `packages.yml` is shared: `cargo xtask dist`, then the installation of each package in
  `debian:13` and `rockylinux:9` containers on x86_64 and aarch64 runners
  (`crates/sops-mini-cli/packaging/check-install.sh`).
- Release steps: bump the version and the changelog, push the tag `vX.Y.Z`, wait for `release.yml`,
  then run `publish-crates.yml` with that tag and approve it in the `crates-io` environment.

## Watching the dependencies
- `nightly.yml`, every day at 05:00 UTC (and on demand): `cargo xtask deny` with the advisories of the
  day, and `cargo xtask outdated`, which fails when a dependency of a `Cargo.toml` has a newer
  version (semver-incompatible ones included) and only lists the updates of `Cargo.lock` alone. A
  failure opens the issue "Nightly checks: cargo xtask deny / outdated", or updates it: its body follows
  the last run, and a comment (which notifies) is added only when the result changes. The issue is
  closed once both checks pass again.
- Dependabot (`.github/dependabot.yml`) opens pull requests every week: one for the minor and patch
  updates of the Rust dependencies, one per major update, and one for the GitHub Actions. Their
  branches are in this repository, so the CI runs on them.

## Packages
`cargo xtask dist` builds one static binary per architecture (musl, cross-built with cargo-zigbuild:
no container nor cross toolchain; Zig is downloaded into `.tools/zig/` when not on `PATH`) with the
`release-lto` profile, then packages it with cargo-deb and cargo-generate-rpm. The same packages install on Debian 13+ and on RHEL 9+ and its
rebuilds (Rocky Linux, AlmaLinux): a static binary does not depend on the C library of the system.
They hold `/usr/bin/sops-mini`, the man page, the bash, zsh and fish completions, the README and the
license. Their content is set in `crates/sops-mini-cli/Cargo.toml` (`[package.metadata.deb]`,
`[package.metadata.generate-rpm]`); the man page and the completions are in
`crates/sops-mini-cli/packaging/`, and a unit test checks that they know every command and option of
`--help`.

## CI secrets and variables
| CI | Name | Content |
|----|------|---------|
| GitHub | `CRATES_IO_TOKEN` (secret of the `crates-io` environment) | crates.io API token, scopes `publish-new` and `publish-update`, crates `sops-mini*` |
