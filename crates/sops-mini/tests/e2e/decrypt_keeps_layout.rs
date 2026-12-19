//! Decryption only replaces values: lines, indentation and comments stay where they are.

use sops_mini::{Format, decrypt};

use crate::support::{encrypted, identities};

#[test]
fn decrypt_keeps_layout() {
    let source = encrypted("02-nested");
    let clear = decrypt(&source, Format::Yaml, &identities("age-classic-1")).unwrap();
    let data_lines: Vec<&str> = source.lines().take_while(|line| *line != "sops:").collect();
    let clear_lines: Vec<&str> = clear.lines().collect();
    assert_eq!(clear_lines.len(), data_lines.len());
    for (clear_line, data_line) in clear_lines.iter().zip(&data_lines) {
        let indent = |line: &str| line.len() - line.trim_start().len();
        assert_eq!(indent(clear_line), indent(data_line));
    }
    assert!(clear.contains("\n    bind_password: bind-secret\n"));
}
