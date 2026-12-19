use std::fs;
use std::path::PathBuf;

use zeroize::Zeroizing;

use super::{Change, write_all};

fn change(path: PathBuf, original: &str, updated: &str) -> Change {
    Change {
        path,
        original: Zeroizing::new(original.to_owned()),
        updated: updated.to_owned(),
        added: vec!["age1new".to_owned()],
        removed: Vec::new(),
    }
}

#[test]
fn a_file_changed_since_it_was_checked_stops_the_writes() {
    let dir = std::env::temp_dir().join(format!("sops-mini-write-all-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (first, second, third) = (dir.join("a.yaml"), dir.join("b.yaml"), dir.join("c.yaml"));
    fs::write(&first, "a: old\n").unwrap();
    fs::write(&second, "b: changed meanwhile\n").unwrap();
    fs::write(&third, "c: old\n").unwrap();
    let changes = [
        change(first.clone(), "a: old\n", "a: new\n"),
        change(second.clone(), "b: old\n", "b: new\n"),
        change(third.clone(), "c: old\n", "c: new\n"),
    ];

    let error = write_all(&changes).unwrap_err().to_string();
    assert!(
        error.ends_with("b.yaml: the file changed since it was checked"),
        "{error}"
    );
    // The first file is written, the one that changed and those after it are left as they were.
    assert_eq!(fs::read_to_string(&first).unwrap(), "a: new\n");
    assert_eq!(
        fs::read_to_string(&second).unwrap(),
        "b: changed meanwhile\n"
    );
    assert_eq!(fs::read_to_string(&third).unwrap(), "c: old\n");

    // A failure on the first file: nothing was written.
    fs::write(&first, "a: changed again\n").unwrap();
    assert!(write_all(&changes[..1]).is_err());
    assert_eq!(fs::read_to_string(&first).unwrap(), "a: changed again\n");
    fs::remove_dir_all(&dir).unwrap();
}
