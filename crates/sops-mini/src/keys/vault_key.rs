//! OpenBao / Vault Transit wrapping of the data key (`sops.hc_vault`, the field name of sops), feature `vault`.
//!
//! Same requests as sops: `PUT {address}/v1/{engine}/encrypt/{key}` with the base64 data key, and
//! `PUT …/decrypt/{key}` with the `vault:v1:…` ciphertext, authenticated by `X-Vault-Token`. TLS uses the
//! operating system trust store, so a server behind an internal CA works once that CA is installed.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};
use zeroize::Zeroizing;

use crate::crypto::data_key::DataKey;
use crate::format::metadata::VaultEntry;
use crate::format::timestamp;
use crate::{Error, VaultKey};

/// Time limit of one request to Vault.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Wraps the data key with a Vault Transit key.
pub(crate) fn wrap(data_key: &DataKey, key: &VaultKey, token: &str) -> Result<VaultEntry, Error> {
    let plaintext = Zeroizing::new(STANDARD.encode(data_key.as_bytes()));
    let body = Zeroizing::new(json!({ "plaintext": plaintext.as_str() }).to_string());
    let response = call(
        key.address(),
        key.engine_path(),
        "encrypt",
        key.key_name(),
        token,
        &body,
    )?;
    let ciphertext = response["data"]["ciphertext"]
        .as_str()
        .ok_or_else(|| vault_error("no ciphertext in the encrypt response"))?;
    Ok(VaultEntry {
        vault_address: key.address().to_owned(),
        engine_path: key.engine_path().to_owned(),
        key_name: key.key_name().to_owned(),
        created_at: timestamp::now(),
        enc: ciphertext.to_owned(),
    })
}

/// Opens a data key wrapped by Vault Transit.
pub(crate) fn unwrap(entry: &VaultEntry, token: &str) -> Result<DataKey, Error> {
    let body = json!({ "ciphertext": entry.enc }).to_string();
    let response = call(
        &entry.vault_address,
        &entry.engine_path,
        "decrypt",
        &entry.key_name,
        token,
        &body,
    )?;
    let encoded = Zeroizing::new(
        response["data"]["plaintext"]
            .as_str()
            .ok_or_else(|| vault_error("no plaintext in the decrypt response"))?
            .to_owned(),
    );
    let bytes = Zeroizing::new(
        STANDARD
            .decode(encoded.as_bytes())
            .map_err(|_| vault_error("the decrypted data key is not base64"))?,
    );
    DataKey::from_slice(&bytes).ok_or_else(|| vault_error("the decrypted data key is not 32 bytes"))
}

/// One Transit request; the response body is JSON.
fn call(
    address: &str,
    engine_path: &str,
    action: &str,
    key_name: &str,
    token: &str,
    body: &str,
) -> Result<Value, Error> {
    let url = format!(
        "{}/v1/{}/{action}/{key_name}",
        address.trim_end_matches('/'),
        engine_path.trim_matches('/')
    );
    let mut response = agent()
        .put(&url)
        .header("X-Vault-Token", token)
        .header("Content-Type", "application/json")
        .send(body)
        .map_err(|error| match error {
            ureq::Error::StatusCode(status) => vault_error(&format!(
                "the server answered HTTP {status} to `{action}` with key `{key_name}`"
            )),
            other => vault_error(&format!(
                "cannot reach the Transit server at {address}: {other}"
            )),
        })?;
    let text = Zeroizing::new(
        response
            .body_mut()
            .read_to_string()
            .map_err(|_| vault_error("unreadable response"))?,
    );
    serde_json::from_str(&text).map_err(|_| vault_error("the response is not JSON"))
}

fn agent() -> Agent {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .tls_config(tls)
        .build()
        .into()
}

fn vault_error(reason: &str) -> Error {
    Error::Vault {
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
#[path = "vault_key_tests.rs"]
mod tests;
