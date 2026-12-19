//! Interoperability with a real OpenBao / Vault server and the real `sops` (run with `--ignored`).
//!
//! Needs `BAO_ADDR` and `BAO_TOKEN` (else `VAULT_ADDR` and `VAULT_TOKEN`), the sops binary (`SOPS_BIN`, else `sops` on `PATH`), and a Transit engine at `transit` with a key named
//! `sops` (`bao secrets enable transit && bao write -f transit/keys/sops`; the CI does it).

use std::env;
use std::fs;
use std::process::Command;

use sops_mini::{Format, Identities, Options, Recipients, VaultKey, decrypt, encrypt};

use crate::support::{assert_same_document, reference, sops_bin};

#[test]
#[ignore = "needs an OpenBao / Vault server (BAO_ADDR, BAO_TOKEN) and the sops binary: run with --ignored"]
fn interop_with_vault() {
    let variable = |bao: &str, vault: &str| {
        env::var(bao)
            .or_else(|_| env::var(vault))
            .unwrap_or_else(|_| panic!("{bao} (or {vault}) is not set"))
    };
    let address = variable("BAO_ADDR", "VAULT_ADDR");
    // sops reads the token from VAULT_TOKEN only.
    let token = variable("BAO_TOKEN", "VAULT_TOKEN");
    let sops = sops_bin();
    let uri = format!("{}/v1/transit/keys/sops", address.trim_end_matches('/'));
    let identities = Identities::new().with_vault_token(token.clone());
    let clear = reference("clear/02-nested.yaml");
    let work = env::temp_dir().join(format!("sops-mini-vault-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();

    // sops-mini writes, sops reads.
    let recipients = Recipients::new().with_vault(VaultKey::from_uri(&uri).unwrap());
    let file = work.join("by-mini.yaml");
    fs::write(
        &file,
        encrypt(
            &clear,
            Format::Yaml,
            &recipients,
            &identities,
            &Options::new(),
        )
        .unwrap(),
    )
    .unwrap();
    let output = Command::new(&sops)
        .args(["decrypt", file.to_str().unwrap()])
        .env("VAULT_TOKEN", &token)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_same_document(
        &String::from_utf8(output.stdout).unwrap(),
        &clear,
        "sops decrypt",
    );

    // sops writes, sops-mini reads.
    let source = work.join("clear.yaml");
    fs::write(&source, &clear).unwrap();
    let output = Command::new(&sops)
        .args([
            "encrypt",
            "--hc-vault-transit",
            &uri,
            source.to_str().unwrap(),
        ])
        .env("VAULT_TOKEN", &token)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let by_sops = String::from_utf8(output.stdout).unwrap();
    assert_same_document(
        &decrypt(&by_sops, Format::Yaml, &identities).unwrap(),
        &clear,
        "sops-mini decrypt",
    );

    fs::remove_dir_all(&work).unwrap();
}
