//! Help (with `--help` or without any argument) and version.

use crate::support::{Workspace, assert_success, stdout};

#[test]
fn cli_help() {
    let workspace = Workspace::new();
    for arguments in [&["--help"][..], &["-h"], &[]] {
        let output = workspace.run(None, arguments, &[]);
        assert_success(&output);
        assert!(stdout(&output).starts_with("sops-mini: "), "{arguments:?}");
        assert!(stdout(&output).contains("updatekeys"), "{arguments:?}");
    }
    let output = workspace.run(None, &["--version"], &[]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!("sops-mini {}\n", env!("CARGO_PKG_VERSION"))
    );
}
