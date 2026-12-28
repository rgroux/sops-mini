//! Replays the seeds and the inputs that once failed (`regressions/`) through the checks of the fuzz
//! targets: `cargo test` is enough, on any toolchain.

use std::fs;
use std::path::Path;

/// Checks every file of the directories (relative to this crate) and returns how many there were.
fn replay(directories: &[&str], check: fn(&[u8])) -> usize {
    let mut count = 0;
    for directory in directories {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            // Shown only when the check fails.
            println!("{}", path.display());
            check(&fs::read(&path).unwrap());
            count += 1;
        }
    }
    count
}

#[test]
fn decrypt() {
    let directories = [
        "../../crates/sops-mini/tests/sops_reference/encrypted",
        "seeds/decrypt",
        "regressions/decrypt",
    ];
    assert!(replay(&directories, sops_mini_fuzz::decrypt::check) > 0);
}

#[test]
fn round_trip() {
    let directories = [
        "../../crates/sops-mini/tests/sops_reference/clear",
        "seeds/round_trip",
        "regressions/round_trip",
    ];
    assert!(replay(&directories, sops_mini_fuzz::round_trip::check) > 0);
}

#[test]
fn edit() {
    let directories = ["seeds/edit", "regressions/edit"];
    assert!(replay(&directories, sops_mini_fuzz::edit::check) > 0);
}
