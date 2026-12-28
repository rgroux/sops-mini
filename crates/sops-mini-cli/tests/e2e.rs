//! End-to-end tests of the `sops-mini` binary: one test per file under `tests/e2e/`.

// Test helpers stop the test on any unexpected state; clippy's test exemption only covers `#[test]`
// functions, not the helpers of an integration test crate.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failure must stop the test"
)]

#[path = "e2e/support.rs"]
mod support;

#[path = "e2e/cli_encrypt_decrypt.rs"]
mod cli_encrypt_decrypt;

#[path = "e2e/cli_sops_config.rs"]
mod cli_sops_config;

#[path = "e2e/cli_default_recipient.rs"]
mod cli_default_recipient;

#[path = "e2e/cli_add_remove_recipients.rs"]
mod cli_add_remove_recipients;

#[path = "e2e/cli_set_unset.rs"]
mod cli_set_unset;

#[cfg(unix)]
#[path = "e2e/cli_updatekeys_many_files.rs"]
mod cli_updatekeys_many_files;

#[cfg(unix)]
#[path = "e2e/cli_edit.rs"]
mod cli_edit;

#[cfg(unix)]
#[path = "e2e/cli_edit_errors.rs"]
mod cli_edit_errors;

#[path = "e2e/cli_updatekeys.rs"]
mod cli_updatekeys;

#[path = "e2e/cli_rules.rs"]
mod cli_rules;

#[path = "e2e/cli_binary.rs"]
mod cli_binary;

#[path = "e2e/cli_errors.rs"]
mod cli_errors;

#[path = "e2e/cli_key_lookup.rs"]
mod cli_key_lookup;

#[path = "e2e/cli_keygen.rs"]
mod cli_keygen;

#[path = "e2e/cli_options.rs"]
mod cli_options;

// Needs an OpenBao / Vault server (`cargo xtask interop`).
#[path = "e2e/interop_with_vault_cli.rs"]
mod interop_with_vault_cli;

// Help and version.
#[path = "e2e/cli_help.rs"]
mod cli_help;
