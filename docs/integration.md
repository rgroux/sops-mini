# Using `sops-mini` in a project

## Getting the crate

### From crates.io
```toml
[dependencies]
sops-mini = "0.2"
```

### From git (HTTPS or SSH)
```toml
[dependencies]
sops-mini = { git = "https://github.com/rgroux/sops-mini.git", tag = "v0.2.2" }
# or
sops-mini = { git = "ssh://git@github.com/rgroux/sops-mini.git", tag = "v0.2.2" }
```
Always pin a `tag` (or a `rev`), never a branch. Cargo finds the `sops-mini` package inside the workspace.

## Features
| Feature | Default | Adds |
|---------|---------|------|
| `json`  | yes     | JSON and binary files (sops-compatible): `Format::Json`, `Format::Binary`, `encrypt_binary`, `decrypt_binary`, `reencrypt_binary` |
| `toml`  | no      | TOML files (sops-mini extension, not readable by `sops`) |
| `vault` | no      | OpenBao / Vault Transit keys (HTTP client) |

```toml
sops-mini = { version = "0.2", features = ["vault"] }
```

## API example
```rust
use sops_mini::{Format, Identities, Options, Recipients, decrypt, encrypt, reencrypt};

fn example() -> Result<(), sops_mini::Error> {
    // Encrypt for one post-quantum age recipient.
    let recipients = Recipients::new().with_age("age1pq1…");
    let clear = "ldap:\n  bind_password: s3cret # yearly\n";
    let file = encrypt(clear, Format::Yaml, &recipients, &Identities::new(), &Options::new())?;

    // Decrypt: the MAC is always verified.
    let identities = Identities::new().with_age("AGE-SECRET-KEY-PQ-1…");
    assert_eq!(decrypt(&file, Format::Yaml, &identities)?, clear);

    // Change values, keeping the data key and recipients (what `sops edit` does).
    let updated = reencrypt(&file, "ldap:\n  bind_password: n3w\n", Format::Yaml, &identities)?;
    let _ = updated;

    // Encrypt only some values (sops `encrypted_regex`).
    let options = Options::new().with_encrypted_regex("^(password|token)$");
    let partial = encrypt("db:\n  host: db.local\n  password: s3cret\n", Format::Yaml, &recipients,
        &Identities::new(), &options)?;
    let _ = partial;
    Ok(())
}
```
Other functions: `update_recipients` (add or remove recipients, like `sops updatekeys`), `rotate`
(new data key, every value encrypted again: use it when removing recipients), `recipients`
(list them without a key), `detect_format` (format from a file name). With the `vault` feature
(OpenBao / Vault Transit),
`Recipients::with_vault(VaultKey::from_uri("https://openbao:8200/v1/transit/keys/sops")?)` and
`Identities::with_vault_token(…)`.

The library never reads files or environment variables: the caller gives the keys. Errors
(`sops_mini::Error`) never contain secret values.
