# sops-mini-cli

**The `sops-mini` command: a replacement of the `sops` CLI for YAML, JSON and binary files, with age
(classic and post-quantum) and OpenBao / Vault Transit keys only.**

Files are compatible with [SOPS](https://github.com/getsops/sops) in both directions (checked against
sops 3.13.3). TOML is supported as a sops-mini extension (not readable by `sops`). Keys are looked up
like sops does (`SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE`, `sops/age/keys.txt`; OpenBao / Vault token from
`BAO_TOKEN`, `VAULT_TOKEN` or `~/.vault-token`), and new files follow the creation rules of `.sops.yaml`.

`.deb` and `.rpm` packages (Debian 13+, RHEL 9+, x86_64 and aarch64) are attached to each
[GitHub release](https://github.com/rgroux/sops-mini/releases).

```sh
cargo install sops-mini-cli

sops-mini keygen --save                # create an age key, added to ~/.config/sops/age/keys.txt
sops-mini encrypt -i secrets.yaml      # encrypt in place, recipients from .sops.yaml
                                       # (or, without one, your first age key, with a warning)
sops-mini decrypt secrets.yaml         # clear content on standard output
sops-mini edit secrets.yaml            # edit in your editor, same data key
sops-mini updatekeys secrets.yaml      # apply the recipients of .sops.yaml
sops-mini updatekeys --add-age age1… --rm-age age1… secrets.yaml   # add and remove recipients
sops-mini updatekeys --rm-age age1… secrets/          # every sops file of a directory
sops-mini recipients secrets.yaml      # list the recipients
printf %s 's3cret' | sops-mini set --key db.password --value-stdin secrets.yaml   # set one value
sops-mini unset --key db.password secrets.yaml                                   # remove one value
```

## Documentation
- [Command-line tool: commands, options, keys, `.sops.yaml`](https://github.com/rgroux/sops-mini/blob/main/docs/cli.md)
- [File format](https://github.com/rgroux/sops-mini/blob/main/docs/format.md)
- [Security](https://github.com/rgroux/sops-mini/blob/main/docs/security.md) and [reporting a vulnerability](https://github.com/rgroux/sops-mini/blob/main/SECURITY.md)
- [Changelog](https://github.com/rgroux/sops-mini/blob/main/CHANGELOG.md)

The library is in the `sops-mini` crate.

## License
[MPL-2.0](https://github.com/rgroux/sops-mini/blob/main/LICENSE)
