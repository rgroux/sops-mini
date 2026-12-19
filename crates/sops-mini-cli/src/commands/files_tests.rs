//! Unit tests of `files.rs`: the failures of an in-place write and the private temporary file. The
//! successful writes are covered by the end-to-end tests.

use std::fs;
use std::path::{Path, PathBuf};

use super::{PrivateTempFile, write_atomically};

/// An empty directory of its own, removed at the end of the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("sops-mini-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        Self(directory)
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_path_without_file_name_is_refused() {
    let error = write_atomically(Path::new(".."), b"x").unwrap_err();
    assert!(error.to_string().contains("not a file name"), "{error}");
}

/// The temporary file is written, then the rename fails (the target is a directory): the temporary
/// file must not stay behind.
#[test]
fn a_failed_write_leaves_no_temporary_file() {
    let scratch = Scratch::new("failed-write");
    fs::create_dir(scratch.0.join("target")).unwrap();
    assert!(write_atomically(&scratch.0.join("target"), b"secret").is_err());
    assert_eq!(scratch.entries(), ["target"]);
}

#[cfg(unix)]
#[test]
fn a_new_file_is_private_and_an_existing_one_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("modes");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

    let new = scratch.0.join("new.yaml");
    write_atomically(&new, b"a").unwrap();
    assert_eq!(mode(&new), 0o600);

    let shared = scratch.0.join("shared.yaml");
    fs::write(&shared, b"old").unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o640)).unwrap();
    write_atomically(&shared, b"new").unwrap();
    assert_eq!(
        (mode(&shared), fs::read(&shared).unwrap()),
        (0o640, b"new".to_vec())
    );
    assert_eq!(scratch.entries(), ["new.yaml", "shared.yaml"]);
}

#[test]
fn the_private_temporary_file_is_removed_with_its_directory() {
    let file = PrivateTempFile::create("secrets.yaml", b"password: s3cret\n").unwrap();
    let directory = file.path.parent().unwrap().to_path_buf();
    assert_eq!(file.read().unwrap().as_slice(), b"password: s3cret\n");
    drop(file);
    assert!(!directory.exists());
}

#[test]
fn a_temporary_file_that_cannot_be_written_is_an_error() {
    // A file name with a directory that does not exist inside the private directory.
    let error = PrivateTempFile::create("missing/secrets.yaml", b"x")
        .map(|_| ())
        .unwrap_err();
    assert!(error.to_string().contains("secrets.yaml"), "{error}");
}
