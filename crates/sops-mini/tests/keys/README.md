<!-- crates/sops-mini/tests/keys/README.md -->
# Test keys

**TEST-ONLY KEYS. They are public on purpose. Never use them to protect real data.**

| File | Type |
|------|------|
| `age-classic-1.txt`, `age-classic-2.txt` | classic X25519 (`age1…`, `AGE-SECRET-KEY-1…`) |
| `age-pq-1.txt`, `age-pq-2.txt` | post-quantum hybrid ML-KEM-768 + X25519 (`age1pq1…`, `AGE-SECRET-KEY-PQ-1…`) |

Generated once with `age-keygen` 1.4.0 (`age-keygen -pq=false -o …` for the classic keys,
`age-keygen -o …` for the post-quantum ones). The recipient (public key) is in each file's comment, or
`age-keygen -y <file>`. Do not regenerate them: the reference files depend on them.
