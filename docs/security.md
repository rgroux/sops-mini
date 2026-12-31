# Security

## Design
- **Encryption**: AES-256-GCM with the 32-byte IV of sops and a fresh random IV (operating system
  generator) for every value on every write; a (key, IV) pair is never reused. Each value is
  authenticated with its path, so a value moved to another key does not decrypt.
- **Integrity**: the MAC (SHA-512 over the clear values) is always verified on read, in constant time,
  before anything is returned; there is no option to skip it. `reencrypt` and `update_recipients` verify
  the existing file first.
- **Post-quantum**: AES-256 and SHA-512 are kept; X25519 is the quantum-vulnerable part, addressed by age
  post-quantum hybrid recipients (`age1pq1…`, ML-KEM-768 + X25519). Writing a file that mixes
  post-quantum and classic recipients is refused unless explicitly allowed (`--allow-mixed-pq`), since
  anyone holding a classic key could open it.
- **Memory**: the data key, identities, OpenBao / Vault token and the crate's own clear buffers are zeroized on
  drop. Known limit: strings handled by `yaml_serde` and `toml_edit`, and the `String` returned by
  `decrypt`, cannot be zeroized by sops-mini.
- **Messages**: no secret value in `Debug`, `Display` or error messages; errors name a path, a line or a
  field. A cipher name read from a file is shown only if it looks like one.
- **Robustness**: `unsafe_code` is forbidden; `unwrap`, `expect` and `panic` are denied outside tests;
  YAML anchors and aliases are refused (no expansion bombs).
- **Fuzzing**: `cargo xtask fuzz` looks for a modified file that would be accepted, a value left in clear
  by the encryption, and a document that changes when it is encrypted and decrypted (see
  [Development](development.md#fuzzing)).
- **YAML**: the values located in the text are compared with those read by the YAML parser; a document that
  the two read differently is refused.

## What is not authenticated (as in sops)
- **Comments** are not part of the MAC. An encrypted comment can be moved to another place of the same
  collection, or removed, without detection; a clear comment can be changed. Do not put secrets in
  comments (sops-mini never encrypts them).
- **Recipients** (`recipient`, `vault_address`, `engine_path`, `key_name`) are not authenticated. A
  modified recipient only makes decryption fail. But a modified `vault_address` makes sops-mini send the
  wrapped data key **and the token** to that address when it decrypts with a token. Use OpenBao / Vault
  tokens only with files from a trusted source (for example your own repository), or decrypt with age
  keys: age entries are always tried first, without network.
- `lastmodified` and the encrypted values are authenticated (through the MAC and AES-GCM).

## Removing a recipient
A recipient who could open a file holds its data key. `sops-mini updatekeys` therefore gives the file a
new data key whenever it removes a recipient, and encrypts every value again (`rotate` in the library;
`update_recipients` alone keeps the data key). The removed recipient can still read any copy they kept
of the older versions: change the secrets themselves if they must not know them.

## OpenBao / Vault Transit (feature `vault`)
- TLS uses the operating system trust store (an internal CA must be installed in it); certificate checks
  cannot be disabled.
- Requests time out after 30 seconds; responses are limited in size by the HTTP client.

## Command-line tool
- In-place writes go through a temporary file with an unpredictable name, created exclusively
  (`O_EXCL`, a planted file or symbolic link makes the write fail), then renamed. Existing permissions
  are kept; new files are created readable by their owner only.
- `edit` writes the clear content in a directory readable by its owner only (`0700` on Unix),
  overwrites it with zeros and removes it after the editor exits.
- `keygen` shows the new secret key on standard output: it may stay in the history of the terminal or in
  the log of a CI job. With `--save` or a file, it writes the secret key only to the key file, whose
  permissions are set to `0600` first, and prints the public key only.
- Keys are read from the same places as sops; the keys read are never printed.

## Security review
Done on the whole code base, during the internal 0.1.x pre-release:
- every path from untrusted input to a panic: none left; slicing uses positions found on character
  boundaries; replacement ranges are checked;
- robustness tests (`decrypt_never_panics`): 900,000 cases of arbitrary text, YAML-like token soups
  and randomly edited sops files, in YAML and TOML, without a panic;
- fixed during the review: a comment on the header line of a block scalar was lost on encryption; a
  multi-line value followed by a comment could absorb the comment on decryption; the temporary file of
  in-place writes had a predictable name and could be redirected by a symbolic link; an error could quote
  the beginning of a clear value starting with `ENC[`.

## Reporting a vulnerability
See [SECURITY.md](../SECURITY.md).
