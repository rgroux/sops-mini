<!-- crates/sops-mini/tests/sops_reference/README.md -->
# Reference files

Files encrypted by the real `sops`. They are the source of truth for the format: where the code and these
files disagree, these files win.

| Folder | Content |
|--------|---------|
| `clear/` | Clear inputs, written by hand (`NN-name.yaml`, `json-NN-name.json`, `binary-NN-name.bin`) |
| `encrypted/` | Written by `sops` (`NN-name.enc.yaml`, `json-NN-name.enc.json`, `binary-NN-name.enc`) |
| `decrypted/` | `sops decrypt` of each encrypted file: the expected clear values |
| `VERSIONS.txt` | `sops` and `age` versions used, generation date |
| `vault_mock.py` | Fake Vault Transit server used by `generate.sh` |

## Cases
| File | Input | Recipients | Covers |
|------|-------|------------|--------|
| 01-flat | 01 | classic-1 | flat map of strings |
| 02-nested | 02 | classic-1 | nested maps |
| 03-lists | 03 | classic-1 | lists of scalars, of maps, nested lists |
| 04-types | 04 | classic-1 | integers, floats, booleans, numeric-looking strings |
| 05-empty | 05 | classic-1 | empty strings, nulls, empty map and list |
| 06-unicode | 06 | classic-1 | non-ASCII values and keys, escapes |
| 07-multiline | 07 | classic-1 | literal and folded blocks, `\n` in quoted strings |
| 08-comments | 08 | classic-1 | comments everywhere (sops encrypts them) |
| 09-unencrypted-suffix | 09 | classic-1 | `_unencrypted` keys, including a whole subtree |
| 10-flow-style | 10 | classic-1 | flow input, written back in block style by sops |
| 11-two-recipients | 01 | classic-1, classic-2 | several recipients |
| 12-edited-twice | 02 | classic-1 | two `sops set` (same data key, new MAC) |
| 13-pq | 02 | pq-1 | post-quantum recipient |
| 14-two-pq | 01 | pq-1, pq-2 | several post-quantum recipients |
| 15-mixed | 01 | classic-1, pq-1 | mixed classic / post-quantum (must be readable) |
| 16-rotated-add | 01 | classic-1, then classic-2 | `sops rotate --add-age` (new data key) |
| 17-vault | 02 | Vault Transit (fake server) | `hc_vault` metadata |
| 18-age-and-vault | 01 | classic-1 and Vault Transit | age and Vault entries together |
| 19-rules | 19 | classic-1 | settings and secrets, comments, lists of maps (default suffix) |
| 20-encrypted-regex | 19 | classic-1 | `encrypted_regex: ^(password\|token)$` |
| 21-unencrypted-regex | 19 | classic-1 | `unencrypted_regex: ^(host\|port\|url)$` (sops encrypts comments) |
| 22-encrypted-regex-subtree | 19 | classic-1 | `encrypted_regex: db`, unanchored: whole subtrees |
| 23-mac-only-encrypted | 19 | classic-1 | `encrypted_regex` with `mac_only_encrypted` (from a creation rule) |
| 24-dates | 24 | classic-1 | dates and times (`type:time`, written back in RFC 3339), encrypted and in clear |
| json-01-types | json-01 | classic-1 | every JSON type, `null`, empty string, escapes, Go float output, `_unencrypted` |
| json-02-nested | json-02 | classic-1 | nested objects and arrays, empty object and array |
| json-03-empty | json-03 | classic-1 | empty object |
| json-04-pq | json-02 | pq-1 | post-quantum recipient |
| json-05-two-recipients | json-01 | classic-1, classic-2 | several recipients |
| json-06-age-and-vault | json-02 | classic-1 and Vault Transit | `hc_vault` metadata in JSON |
| json-07-encrypted-regex | json-02 | classic-1 | `encrypted_regex` in JSON |
| binary-01-bytes | binary-01 | classic-1 | binary file: NUL, invalid UTF-8, CR LF |
| binary-02-empty | binary-02 | classic-1 | empty binary file (`"data": ""`) |
| binary-03-pq | binary-01 | pq-1 | binary file, post-quantum recipient |

## Regenerating
```sh
SOPS_BIN=/path/to/sops AGE_KEYGEN=/path/to/age-keygen ./generate.sh
```
`sops` 3.12 or later is required (post-quantum recipients). Each run gives new ciphertexts: commit only
when the inputs or the `sops` version change.

Vault files are written through `vault_mock.py`, a fake Transit server (needs `python3`; no cryptography:
the "ciphertext" is the base64 of `<key>:<plaintext>`). Their metadata is exactly what sops writes; the
tests point `vault_address` at the same fake server written in Rust (`tests/e2e/vault_mock.rs`).
Interoperability with a real Vault is tested by `interop_with_vault` (`#[ignore]`, run by the CI).
