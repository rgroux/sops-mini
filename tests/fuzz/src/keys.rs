//! The public test keys of the reference files.

use sops_mini::{Identities, Recipients};

const KEY_FILES: [&str; 4] = [
    include_str!("../../../crates/sops-mini/tests/keys/age-classic-1.txt"),
    include_str!("../../../crates/sops-mini/tests/keys/age-classic-2.txt"),
    include_str!("../../../crates/sops-mini/tests/keys/age-pq-1.txt"),
    include_str!("../../../crates/sops-mini/tests/keys/age-pq-2.txt"),
];

/// Every test identity.
pub(crate) fn identities() -> Identities {
    KEY_FILES
        .iter()
        .fold(Identities::new(), |identities, file| {
            identities.with_age(secret(file))
        })
}

/// The identity of [`recipient`] alone.
pub(crate) fn identity() -> Identities {
    Identities::new().with_age(secret(KEY_FILES[0]))
}

/// The first classic key: the fastest kind.
pub(crate) fn recipient() -> Recipients {
    let public = KEY_FILES[0]
        .lines()
        .find_map(|line| line.strip_prefix("# public key: "))
        .expect("a key file gives its public key in a comment");
    Recipients::new().with_age(public)
}

fn secret(file: &str) -> &str {
    file.lines()
        .find(|line| line.starts_with("AGE-SECRET-KEY"))
        .expect("a key file holds a secret key")
}
