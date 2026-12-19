# sops-mini

**SOPS-compatible encryption of YAML, JSON and binary files, with age (classic and post-quantum) and
OpenBao / Vault Transit keys only.**

`sops-mini` covers a deliberately reduced part of [SOPS](https://github.com/getsops/sops). Within that
scope it is compatible with `sops` in both directions: files written by `sops` are read by
`sops-mini`, files written by `sops-mini` are read and edited by `sops` (checked against sops
3.13.3). Everything else (PGP, cloud KMS, Shamir key groups, dotenv / INI) is refused with an explicit
error. The command-line tool is in the `sops-mini-cli` crate.

```toml
[dependencies]
sops-mini = "0.2"
```
See [Using the crate in a project](https://github.com/rgroux/sops-mini/blob/master/docs/integration.md).

```rust,no_run
use sops_mini::{Format, Identities, decrypt};

let encrypted = std::fs::read_to_string("secrets.yaml")?;
let identities = Identities::new().with_age(std::env::var("AGE_KEY")?);
let clear = decrypt(&encrypted, Format::Yaml, &identities)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Features
| Feature | Default | Adds |
|---------|---------|------|
| `json`  | yes     | JSON and binary files (sops-compatible) |
| `toml`  | no      | TOML files (sops-mini extension, **not readable by `sops`**) |
| `vault` | no      | OpenBao / Vault Transit keys (HTTP client) |

## Documentation
- [Using the crate in a project](https://github.com/rgroux/sops-mini/blob/master/docs/integration.md)
- [File format](https://github.com/rgroux/sops-mini/blob/master/docs/format.md)
- [Security](https://github.com/rgroux/sops-mini/blob/master/docs/security.md) and [reporting a vulnerability](https://github.com/rgroux/sops-mini/blob/master/SECURITY.md)
- [Changelog](https://github.com/rgroux/sops-mini/blob/master/CHANGELOG.md)

## License
[MPL-2.0](https://github.com/rgroux/sops-mini/blob/master/LICENSE)
