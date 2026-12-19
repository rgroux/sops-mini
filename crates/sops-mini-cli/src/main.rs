//! `sops-mini`: command-line tool for SOPS-compatible files with age and OpenBao / Vault Transit keys.
//!
//! It replaces the `sops` command for the scope of `sops-mini`: `encrypt`, `decrypt`, `edit`,
//! `updatekeys` (and `recipients`), with the same key lookup and `.sops.yaml` creation rules.

mod args;
mod commands;
mod edit_value;
mod error;
mod help;
mod key_path;
mod keys_lookup;
mod sops_config;

use std::process::ExitCode;

use args::Parsed;

/// Exit code of a command that failed.
const FAILURE: u8 = 1;
/// Exit code of invalid arguments.
const USAGE: u8 = 2;

fn main() -> ExitCode {
    match args::parse(std::env::args_os().skip(1)) {
        Err(error) => {
            eprintln!("sops-mini: {error}");
            ExitCode::from(USAGE)
        }
        Ok(Parsed::Help(command)) => {
            match command {
                Some(command) => print!("{}", help::of(command)),
                None => print!("{}", help::full()),
            }
            ExitCode::SUCCESS
        }
        Ok(Parsed::Version) => {
            println!("sops-mini {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Parsed::Run(arguments)) => match commands::run(&arguments) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("sops-mini: error: {error}");
                ExitCode::from(FAILURE)
            }
        },
    }
}
