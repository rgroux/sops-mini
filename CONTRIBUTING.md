# Contributing to sops-mini

Thank you for your interest in sops-mini. Bug reports, fixes, tests and documentation are welcome.

This project follows the [Code of Conduct](CODE_OF_CONDUCT.md): by taking part, you agree to it.

## Security issues

Do not open a public issue for a vulnerability: follow [SECURITY.md](SECURITY.md).

## Reporting a bug

Open an issue with:
- the version (`sops-mini --version`, or the crate version) and the operating system;
- what you ran, what you expected and what happened;
- a minimal file that shows the problem, encrypted for a throwaway key.

Never put real secrets, real keys or tokens in an issue, a test or a pull request.

## Proposing a change

For anything larger than a small fix, open an issue first to agree on the approach. sops-mini keeps a
small scope on purpose (see [Scope and non-goals](README.md#scope)): a new feature may be declined
even when it works.

Compatibility with `sops` is the first rule: a file written by sops-mini must be readable by `sops`,
and the other way round, for every format that both support. A change of the file format needs an
interoperability test against the `sops` binary.

## Development

Everything goes through `cargo xtask`, the same on a workstation and in CI. The details are in
[docs/development.md](docs/development.md) and [xtask/README.md](xtask/README.md).

```sh
cargo xtask tools     # installs the missing tools into .tools/ (nothing system-wide)
cargo xtask verify    # fmt, clippy, tests and docs: must pass before a pull request
cargo xtask deny      # licenses, advisories, bans, sources of the dependencies
cargo xtask interop   # optional: interoperability with the sops binary and OpenBao
```

Rules, also checked by the lints of the workspace:
- Code, identifiers, comments, documentation and commit messages in English.
- No `unsafe`; no `unwrap`, `expect` or `panic` outside tests: errors are returned.
- Every public item is documented; warnings are fixed, not silenced.
- Every change comes with tests; a bug fix comes with a test that fails without it.
- A new dependency is justified in the pull request, accepted by `cargo xtask deny`, and listed in
  alphabetical order in `Cargo.toml`.
- The MSRV (`rust-version` in `Cargo.toml`) is not raised without a reason.

## Pull requests

- One topic per pull request, with a description of what changes and why.
- A change visible to users gets an entry under `[Unreleased]` in [CHANGELOG.md](CHANGELOG.md)
  ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)). Releases and version numbers are
  handled by the maintainer.
- The CI must pass. The interoperability tests run in CI with `sops` and an OpenBao server.

## License

sops-mini is licensed under the [Mozilla Public License 2.0](LICENSE). By submitting a contribution,
you agree that it is licensed under the same terms.
