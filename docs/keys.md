# How the keys work: age and OpenBao / Vault

Every file has its own random **data key** (32 bytes): it encrypts each value (AES-256-GCM) and the MAC.
age and OpenBao / Vault never touch the values: they only **wrap the data key**, once per recipient, and the wrapped
copies are stored in the `sops` section (`sops.age`, `sops.hc_vault`). One working entry is enough to
decrypt; a file can mix age and OpenBao / Vault recipients. On decryption, sops-mini tries the age identities
first, then the OpenBao / Vault token.

## age
Encrypting needs only the public key (`age1…`, or `age1pq1…` for post-quantum). Decrypting needs the
private key, a long-lived secret kept on the machine. sops-mini looks for it like sops: `SOPS_AGE_KEY`,
`SOPS_AGE_KEY_FILE`, then `sops/age/keys.txt` in the user configuration directory
(`~/.config/sops/age/keys.txt` on Linux).

```mermaid
sequenceDiagram
    actor Owner as Recipient
    actor User
    participant CLI as sops-mini
    participant Key as age key file (local)
    participant File as secrets.yaml

    rect rgba(59, 130, 246, 0.18)
    Note over Owner,Key: 1. Key setup (once per recipient)
    Owner->>Key: sops-mini keygen --classic --save (adds to ~/.config/sops/age/keys.txt)
    Note over Key: private key AGE-SECRET-KEY-1...<br/>long-lived secret, kept on the machine
    Owner-->>User: share the public key age1...
    end

    rect rgba(34, 197, 94, 0.18)
    Note over User,File: 2. Encryption (public key only)
    User->>CLI: sops-mini encrypt -i --age age1... secrets.yaml
    CLI->>CLI: random data key, encrypt values (AES-256-GCM) + MAC
    CLI->>CLI: wrap the data key with the age public key
    CLI->>File: write values + sops.age entry
    end

    rect rgba(249, 115, 22, 0.18)
    Note over Owner,File: 3. Decryption (private key needed)
    Owner->>CLI: sops-mini decrypt secrets.yaml
    CLI->>Key: load the private key (SOPS_AGE_KEY, SOPS_AGE_KEY_FILE or keys.txt)
    CLI->>File: read the sops.age entry
    CLI->>CLI: unwrap the data key, decrypt values locally, check the MAC
    CLI-->>Owner: plaintext
    end
```

## OpenBao / Vault Transit (feature `vault`)
The key exists only inside the server (OpenBao / Vault) and is never exported. Each operation sends the
data key (or its wrapped form) to the server with a token, and its policies decide who may encrypt or decrypt. The
recipient is a Transit key URI, given with `--vault-transit` or `hc_vault_transit_uri` in `.sops.yaml`
(the name sops uses); the token comes from `BAO_TOKEN`, else `VAULT_TOKEN`, else `~/.vault-token` (the
file `bao login` writes).

```mermaid
sequenceDiagram
    actor Admin as OpenBao / Vault admin
    actor User
    participant CLI as sops-mini
    participant Bao as OpenBao / Vault (Transit)
    participant File as secrets.yaml

    rect rgba(59, 130, 246, 0.18)
    Note over Admin,Bao: 1. Key setup (once)
    Admin->>Bao: bao secrets enable transit
    Admin->>Bao: bao write -f transit/keys/sops
    Note over Bao: Transit key created inside the server<br/>(never exported)
    Admin->>Bao: policy: allow encrypt and decrypt on transit/keys/sops
    end

    rect rgba(34, 197, 94, 0.18)
    Note over User,File: 2. Encryption
    User->>Bao: bao login
    Bao-->>User: token (saved in ~/.vault-token)
    User->>CLI: sops-mini encrypt -i --vault-transit https://openbao:8200/v1/transit/keys/sops secrets.yaml
    CLI->>CLI: random data key, encrypt values (AES-256-GCM) + MAC
    CLI->>Bao: PUT /v1/transit/encrypt/sops (data key) + X-Vault-Token
    Bao-->>CLI: vault:v1:... (wrapped data key)
    CLI->>File: write values + sops.hc_vault entry
    end

    rect rgba(249, 115, 22, 0.18)
    Note over User,File: 3. Decryption
    User->>CLI: sops-mini decrypt secrets.yaml
    CLI->>File: read the sops.hc_vault entry (vault:v1:...)
    CLI->>Bao: PUT /v1/transit/decrypt/sops + X-Vault-Token
    Note over Bao: checks the token policy
    Bao-->>CLI: data key
    CLI->>CLI: decrypt values locally, check the MAC
    CLI-->>User: plaintext
    end
```

`hc_vault`, `vault:v1:` and `X-Vault-Token` are the names of the sops format and of the Transit API,
kept as they are so that files stay readable by sops.

## age or OpenBao / Vault?
With age, encrypting only needs a public key, but every reader keeps a permanent private key on their
machine. With OpenBao / Vault, no key leaves the server: access goes through short-lived tokens controlled by
policies, and the server audits each use. See also [security.md](security.md) and the [command-line tool](cli.md).
