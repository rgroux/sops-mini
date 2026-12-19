//! End-to-end tests orchestrator: one test per file under `tests/e2e/`, using the public API only.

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

#[path = "e2e/decrypt_reference_files.rs"]
mod decrypt_reference_files;

#[path = "e2e/decrypt_with_each_recipient.rs"]
mod decrypt_with_each_recipient;

#[path = "e2e/decrypt_without_matching_key.rs"]
mod decrypt_without_matching_key;

#[path = "e2e/decrypt_detects_tampering.rs"]
mod decrypt_detects_tampering;

#[path = "e2e/decrypt_refuses_unsupported.rs"]
mod decrypt_refuses_unsupported;

#[path = "e2e/decrypt_keeps_layout.rs"]
mod decrypt_keeps_layout;

#[path = "e2e/recipients_listing.rs"]
mod recipients_listing;

#[path = "e2e/encrypt_round_trip.rs"]
mod encrypt_round_trip;

#[path = "e2e/encrypt_refusals.rs"]
mod encrypt_refusals;

#[path = "e2e/encrypt_with_rules.rs"]
mod encrypt_with_rules;

#[path = "e2e/reencrypt_keeps_data_key.rs"]
mod reencrypt_keeps_data_key;

#[path = "e2e/update_recipients_add_remove.rs"]
mod update_recipients_add_remove;

#[path = "e2e/rotate_data_key.rs"]
mod rotate_data_key;

#[path = "e2e/encrypt_round_trip_proptest.rs"]
mod encrypt_round_trip_proptest;

#[path = "e2e/interop_with_sops.rs"]
mod interop_with_sops;

#[path = "e2e/interop_rules_with_sops.rs"]
mod interop_rules_with_sops;

#[cfg(feature = "json")]
#[path = "e2e/decrypt_json_reference_files.rs"]
mod decrypt_json_reference_files;

#[cfg(feature = "json")]
#[path = "e2e/interop_json_with_sops.rs"]
mod interop_json_with_sops;

#[cfg(feature = "json")]
#[path = "e2e/decrypt_binary_reference_files.rs"]
mod decrypt_binary_reference_files;

#[cfg(feature = "json")]
#[path = "e2e/interop_binary_with_sops.rs"]
mod interop_binary_with_sops;

#[cfg(feature = "vault")]
#[path = "e2e/vault_mock.rs"]
mod vault_mock;

#[cfg(feature = "vault")]
#[path = "e2e/vault_round_trip.rs"]
mod vault_round_trip;

#[cfg(not(feature = "vault"))]
#[path = "e2e/vault_feature_disabled.rs"]
mod vault_feature_disabled;

#[cfg(feature = "vault")]
#[path = "e2e/interop_with_vault.rs"]
mod interop_with_vault;

#[cfg(feature = "toml")]
#[path = "e2e/toml_round_trip.rs"]
mod toml_round_trip;

#[path = "e2e/decrypt_never_panics.rs"]
mod decrypt_never_panics;
