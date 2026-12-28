//! Finding identities like sops does: age keys from `SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE` and the user
//! configuration file; the OpenBao / Vault token from `BAO_TOKEN`, `VAULT_TOKEN` or `~/.vault-token`.

use std::env;
use std::fs;
use std::path::PathBuf;

use sops_mini::Identities;
use zeroize::Zeroizing;

use crate::error::CliError;

/// Every identity available to the current user.
pub(crate) fn identities() -> Result<Identities, CliError> {
    let mut identities = Identities::new();
    let mut add_keys = |text: &str| {
        for key in age_keys(text) {
            identities = std::mem::take(&mut identities).with_age(key);
        }
    };
    if let Some(keys) = env::var_os("SOPS_AGE_KEY") {
        add_keys(&Zeroizing::new(keys.to_string_lossy().into_owned()));
    }
    if let Some(path) = env::var_os("SOPS_AGE_KEY_FILE") {
        let path = PathBuf::from(path);
        let text =
            Zeroizing::new(fs::read_to_string(&path).map_err(|error| CliError::io(&path, error))?);
        add_keys(&text);
    }
    if let Some(path) = default_key_file().filter(|path| path.is_file()) {
        let text =
            Zeroizing::new(fs::read_to_string(&path).map_err(|error| CliError::io(&path, error))?);
        add_keys(&text);
    }
    if let Some(token) = vault_token() {
        identities = identities.with_vault_token(token.as_str());
    }
    Ok(identities)
}

/// The recipient of new files when nothing else gives one: the public key of the first age identity,
/// looked up in the same order as [`identities`], with where it was found (for the warning).
pub(crate) fn default_age_recipient() -> Result<Option<(String, String)>, CliError> {
    let mut sources: Vec<(String, Zeroizing<String>)> = Vec::new();
    if let Some(keys) = env::var_os("SOPS_AGE_KEY") {
        sources.push((
            "SOPS_AGE_KEY".to_owned(),
            Zeroizing::new(keys.to_string_lossy().into_owned()),
        ));
    }
    if let Some(path) = env::var_os("SOPS_AGE_KEY_FILE") {
        let path = PathBuf::from(path);
        let text =
            Zeroizing::new(fs::read_to_string(&path).map_err(|error| CliError::io(&path, error))?);
        sources.push((path.display().to_string(), text));
    }
    if let Some(path) = default_key_file().filter(|path| path.is_file()) {
        let text =
            Zeroizing::new(fs::read_to_string(&path).map_err(|error| CliError::io(&path, error))?);
        sources.push((path.display().to_string(), text));
    }
    for (source, text) in &sources {
        if let Some(key) = age_keys(text).first() {
            let key = Zeroizing::new(key.clone());
            return Ok(Some((age_public_key(&key, source)?, source.clone())));
        }
    }
    Ok(None)
}

/// Public key (`age1…` or `age1pq1…`) of an age secret key; the error names the source, never the key.
fn age_public_key(secret: &str, source: &str) -> Result<String, CliError> {
    let invalid = || CliError::message(format!("{source}: invalid age secret key"));
    if secret.starts_with("AGE-SECRET-KEY-PQ-1") {
        let identity: age::pq::Identity = secret.parse().map_err(|_| invalid())?;
        Ok(identity.to_public().to_string())
    } else {
        let identity: age::x25519::Identity = secret.parse().map_err(|_| invalid())?;
        Ok(identity.to_public().to_string())
    }
}

/// age secret keys in a text: key files (with `#` comments) or keys separated by spaces or new lines.
pub(crate) fn age_keys(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .filter(|word| word.starts_with("AGE-SECRET-KEY-"))
        .map(str::to_owned)
        .collect()
}

/// `sops/age/keys.txt` in the user configuration directory (as Go's `os.UserConfigDir`).
pub(crate) fn default_key_file() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        env::var_os("AppData").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    };
    base.map(|base| base.join("sops").join("age").join("keys.txt"))
}

/// OpenBao / Vault token from `BAO_TOKEN`, else `VAULT_TOKEN` (as the `bao` command reads them), else
/// `~/.vault-token`, the file that both `bao login` and `vault login` write.
fn vault_token() -> Option<Zeroizing<String>> {
    for variable in ["BAO_TOKEN", "VAULT_TOKEN"] {
        if let Ok(token) = env::var(variable) {
            return Some(Zeroizing::new(token.trim().to_owned()));
        }
    }
    let path = PathBuf::from(env::var_os("HOME")?).join(".vault-token");
    let token = Zeroizing::new(fs::read_to_string(path).ok()?);
    let token = token.trim();
    (!token.is_empty()).then(|| Zeroizing::new(token.to_owned()))
}

#[cfg(test)]
#[path = "keys_lookup_tests.rs"]
mod tests;
