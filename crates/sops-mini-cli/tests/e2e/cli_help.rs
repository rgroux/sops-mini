//! General help (`--help` or no argument: the commands and every option), the help of one command, and version.

use crate::support::{Workspace, assert_success, stdout};

#[test]
fn cli_help() {
    let workspace = Workspace::new();
    for arguments in [&["--help"][..], &["-h"], &[]] {
        let output = workspace.run(None, arguments, &[]);
        assert_success(&output);
        assert!(stdout(&output).starts_with("sops-mini: "), "{arguments:?}");
        // The general help: every option once, not the help of each command.
        let text = stdout(&output);
        assert!(text.contains("--rm-age"), "{arguments:?}");
        assert!(text.contains("--value-stdin"), "{arguments:?}");
        assert!(!text.contains("sops-mini updatekeys: "), "{arguments:?}");
    }
    // The help of a command: its own options only.
    for arguments in [
        &["updatekeys", "--help"][..],
        &["updatekeys", "-h"],
        &["help", "updatekeys"],
    ] {
        let output = workspace.run(None, arguments, &[]);
        assert_success(&output);
        let text = stdout(&output);
        assert!(text.starts_with("sops-mini updatekeys: "), "{arguments:?}");
        assert!(text.contains("--rm-age"), "{arguments:?}");
        assert!(!text.contains("--in-place"), "{arguments:?}");
    }
    let output = workspace.run(None, &["--bogus"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("see `sops-mini --help`"),
        "{output:?}"
    );
    let output = workspace.run(None, &["decrypt", "--rm-age", "x", "f"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("see `sops-mini decrypt --help`"),
        "{output:?}"
    );

    let output = workspace.run(None, &["--version"], &[]);
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        format!("sops-mini {}\n", env!("CARGO_PKG_VERSION"))
    );
}
