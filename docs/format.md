# File format

The observations below come from the reference files (`crates/sops-mini/tests/sops_reference/`),
written by `sops` 3.13.3 with `age` 1.4.0.

## Observed behaviour of `sops` 3.13.3

### Encrypted values
- Form: `ENC[AES256_GCM,data:<b64>,iv:<b64>,tag:<b64>,type:<type>]`, standard base64 with padding.
- IV: **32 bytes**; tag: 16 bytes; `data` has the length of the clear text.
- Types written: `str`, `int`, `float`, `bool`, `time` (YAML), `comment`.

### Clear text of values before encryption
- Integers: decimal (`9007199254740993` kept exactly).
- Floats: Go `strconv.FormatFloat(f, 'f', -1, 64)`, never an exponent: `1.0` → `1`, `1e10` →
  `10000000000`, `1.5e-7` → `0.00000015`, `1.7976931348623157e308` → 309 digits.
- YAML numbers are those of Go `yaml.v3`: underscores are removed, a leading `0` means octal (`0644` is
  420), `0x`, `0o` and `0b` prefixes are read in both cases, and digits that are not octal give a float
  (`0864` is 864). `yaml_serde` takes them for strings: sops-mini reads them itself.
- YAML dates and times are those of Go `yaml.v3`: `2020-1-2`, `2020-1-2 3:4:5.6` (UTC) and
  `2020-1-2T3:4:5.6` with `Z` or an offset. Their type is `time` and their text is RFC 3339
  (`2020-01-02T00:00:00Z`), which is also what `sops decrypt` writes. One left in clear keeps its text in the
  file, and enters the MAC in RFC 3339. Any other form (`2020-01-02T03:04`), or a date between quotes, is a string.
- Booleans: `True` / `False`, capitalized (inherited from the first, Python, version of sops), in the
  encrypted text and in the MAC input. Found by the interoperability test: `true` decrypts, but gives a
  MAC that sops does not accept.
- Note: `sops decrypt` *prints* floats differently (`1e+10`, `1.5e-07`); that is its YAML emitter, not the
  encrypted text.

### Keys
- YAML: only strings. `sops` refuses `8080:`, `true:` or `null:`; `"8080":` is accepted. sops-mini refuses them
  when it encrypts, and still opens the files that its earlier versions wrote with them.
- JSON: a key written twice in an object is kept twice, each value encrypted and in the MAC.

### Known differences
- Integers above 64 signed bits are refused by `sops`; sops-mini accepts them up to 64 unsigned bits.

### Values that are not encrypted
- Empty strings (`""`, `''`) and nulls (empty value, `null`, `~`) stay as they are (`""` and `null` in the
  output).
- Empty collections `{}` and `[]` are written in flow style: the YAML scanner must accept them.
- An empty document (`{}` as root) is encrypted into the `sops` section alone, and such a file decrypts
  to `{}`.
- The encryption rule of the file (one at most, see [Encryption rules](#encryption-rules)) leaves some
  values clear: by default, keys ending with `unencrypted_suffix` (`_unencrypted`), whose value **and
  whole subtree** stay clear.

### Comments
- Every comment is encrypted, trailing comments included: `#ENC[…,type:comment]`.
- A clear comment in an encrypted file is accepted by `sops decrypt`, with a warning
  ("Found possibly unencrypted comment in file"). Comments are therefore **not part of the MAC**.
- `sops` moves a trailing comment onto its own line above the value.
- Inside a list, an encrypted comment is written as a **list item**: `- ENC[…,type:comment]`. On
  decryption it becomes a `# …` line again.

### Layout
- `sops` rewrites the whole document: 4-space indentation, flow collections turned into block style,
  anchors expanded (and merge keys `<<` broken), only the first document of a multi-document file kept.

### Metadata (`sops` map, in this order)
```yaml
sops:
    age:
        - enc: |
            -----BEGIN AGE ENCRYPTED FILE-----
            …
            -----END AGE ENCRYPTED FILE-----
          recipient: age1…
    lastmodified: "2026-12-14T23:40:24Z"
    mac: ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]
    unencrypted_suffix: _unencrypted
    version: 3.13.3
```
- With Vault Transit, `hc_vault` comes after `age`, its fields in alphabetical order:
  ```yaml
      hc_vault:
          - created_at: "2026-12-15T00:31:52Z"
            enc: vault:v1:…
            engine_path: transit
            key_name: sops
            vault_address: http://127.0.0.1:8299
  ```
  The data key is sent base64-encoded with `PUT /v1/<engine>/encrypt/<key>` (and `decrypt`).
- No empty entries for other key types (`kms`, `pgp`…).
- `mac`: 128 clear characters (SHA-512 in hex).
- Post-quantum recipients (`age1pq1…`) are stored the same way; one `enc` per recipient.

### Additional data (confirmed by decrypting the reference files)
- A value: the keys from the root joined and ended by `:` (`ldap:bind_password:`). List items add no
  segment: every item of `list` uses `list:`.
- A comment: the path of the collection that contains it (`:` at the root, `section:` inside `section`,
  `list:` for a comment item of `list`). A trailing comment belongs to the collection of its line.
- The MAC: the text of `lastmodified`.

### MAC input (confirmed)
- The clear text of every value in document order, **including values left clear by the encryption
  rule**, excluding comments. Empty strings and nulls add nothing.
- With `mac_only_encrypted: true`, only the encrypted values, after a fixed initialization: sops first
  hashes the 32 bytes of SHA-256(`sops`) (its `MACOnlyEncryptedInitialization`).

### Files written by sops-mini
- Comments stay in clear. `sops` reads them, with the warning "Found possibly unencrypted comment in
  file", and encrypts them if the file is later edited with `sops`.
- The `sops` section is written like sops 3.13.3 writes it, with `version: 3.13.3` (the format version).

### Differences in `sops decrypt` output
- `sops decrypt` prints the float `1.0` as `1`, which reads back as an integer; sops-mini writes `1.0`
  and keeps the type.
- `sops decrypt` moves trailing comments onto their own line; sops-mini leaves them in place.

## Encryption rules
A file has at most one rule, written in its `sops` section (sops refuses more than one):

| Rule | Encrypted values |
|------|------------------|
| `unencrypted_suffix: _unencrypted` (default) | all but those with a key of their path ending with the suffix |
| `encrypted_regex: <regex>` | only those with a key of their path matching |
| `unencrypted_regex: <regex>` | all but those with a key of their path matching |

- Every key of the path is tested (list items add none), so a rule covers whole subtrees.
- The regular expressions use the RE2 syntax of Go, searched anywhere in the key: `db` matches
  `mydb_settings`; anchor them (`^(password|token)$`) to match whole keys. A value whose key does not
  match an `encrypted_regex` stays **clear without any error**.
- `mac_only_encrypted: true` (set by a sops creation rule) restricts the MAC to the encrypted values;
  sops-mini reads and keeps it.
- With a regex rule, sops writes no `unencrypted_suffix`. Under `unencrypted_regex`, sops also encrypts
  the comments of encrypted paths; sops-mini decrypts them and never encrypts comments.
- Refused: `encrypted_suffix`, `encrypted_comment_regex`, `unencrypted_comment_regex`.

New files get the rule of `Options::with_encrypted_regex` / `with_unencrypted_regex` (command line
`--encrypted-regex` / `--unencrypted-regex`, or the `.sops.yaml` creation rule), else the default
suffix; existing files keep their rule.

## JSON (feature `json`, on by default)
Compatible with sops in both directions. The rules are those of YAML:
- every string, number and boolean becomes `"ENC[AES256_GCM,…]"`; `null` and empty strings stay as they
  are (outside the MAC for `null`); `unencrypted_suffix` applies;
- additional data: keys from the root joined by `:`; array items add no segment;
- MAC over the clear values in document order (objects keep their key order);
- a number is an integer when it has no fraction or exponent and fits in 64 bits, a float otherwise
  (Go `json.Number`, as sops reads it);
- the top level must be an object, as sops requires.

JSON has no comments, so like sops the file is written again in the layout of sops (Go
`encoding/json`): tab indentation, `<`, `>`, `&`, U+2028 and U+2029 escaped as `\u` sequences, floats
in the shortest form (`1`, `1e+21`, `1e-7`), the `sops` object last with its keys in alphabetical
order. The decrypted output is therefore identical to the output of `sops decrypt`:
```json
{
	"password": "ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]",
	"sops": {
		"age": [
			{
				"enc": "-----BEGIN AGE ENCRYPTED FILE-----\n…\n-----END AGE ENCRYPTED FILE-----\n",
				"recipient": "age1…"
			}
		],
		"lastmodified": "2026-12-15T10:07:39Z",
		"mac": "ENC[AES256_GCM,…,type:str]",
		"unencrypted_suffix": "_unencrypted",
		"version": "3.13.3"
	}
}
```

## Binary files (feature `json`)
Compatible with sops in both directions. The whole content (any bytes) is one value, `data`, in the JSON
envelope of sops:
```json
{
	"data": "ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]",
	"sops": {
		"age": [ … ],
		"lastmodified": "…",
		"mac": "ENC[AES256_GCM,…,type:str]",
		"version": "3.13.3"
	}
}
```
- additional data `data:`; the MAC is the hash of the content;
- an empty content stays `"data": ""`, as sops leaves empty strings;
- no `unencrypted_suffix` in the metadata (sops writes none for binary files);
- a file with any other field than `data` and `sops` is refused, as sops does.

The library gives `encrypt_binary`, `decrypt_binary` and `reencrypt_binary` for any bytes; the other
functions accept `Format::Binary` for UTF-8 contents.

## TOML (sops-mini extension, feature `toml`)
**sops cannot read these files.** The same rules apply as for YAML:
- every scalar becomes a basic string `"ENC[AES256_GCM,…]"`, spaces and comments around it kept;
- additional data: keys from the root joined by `:`; array items (and arrays of tables) add no segment;
- MAC over the clear values in the order of the document as `toml_edit` walks it (each table's entries,
  sub-tables in place);
- TOML dates and times use `type:datetime`, their text being the TOML text;
- comments are kept and never encrypted; empty strings stay as they are; `unencrypted_suffix` applies.

Metadata, at the end of the file:
```toml
[sops]
lastmodified = "2026-12-15T00:31:52Z"
mac = "ENC[AES256_GCM,…,type:str]"
unencrypted_suffix = "_unencrypted"
version = "3.13.3"

[[sops.age]]
enc = '''
-----BEGIN AGE ENCRYPTED FILE-----
…
-----END AGE ENCRYPTED FILE-----
'''
recipient = "age1…"
```
`[[sops.hc_vault]]` tables carry `created_at`, `enc`, `engine_path`, `key_name`, `vault_address`.
