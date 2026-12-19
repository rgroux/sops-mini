use super::{lock_updates, outdated_requirements};

#[test]
fn requirements_to_change_are_read_from_the_table() {
    let report = "\
name      old req compatible latest  new req
====      ======= ========== ======  =======
toml_edit 0.25.0  0.25.22    0.25.22 0.25.22
pinned    =1.0.0  1.0.0      2.0.0   =1.0.0  pinned
";
    assert_eq!(
        outdated_requirements(report),
        ["toml_edit 0.25.0 → 0.25.22"]
    );
    assert_eq!(outdated_requirements(""), Vec::<String>::new());
}

#[test]
fn lock_updates_leave_the_index_out() {
    let stderr = "\
    Updating crates.io index
     Locking 2 packages to latest compatible versions
    Updating cc v1.2.0 -> v1.2.1
      Adding windows-link v0.100.0
warning: not updating lockfile due to dry run
";
    assert_eq!(
        lock_updates(stderr),
        [
            "Updating cc v1.2.0 -> v1.2.1",
            "Adding windows-link v0.100.0"
        ]
    );
}
