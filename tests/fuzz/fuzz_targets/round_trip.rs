//! libFuzzer entry point of [`sops_mini_fuzz::round_trip::check`].

#![cfg_attr(fuzzing, no_main)]

#[cfg(fuzzing)]
libfuzzer_sys::fuzz_target!(|input: &[u8]| sops_mini_fuzz::round_trip::check(input));

/// Without cargo-fuzz there is no libFuzzer to link: nothing to run.
#[cfg(not(fuzzing))]
fn main() {
    eprintln!("run it with `cargo xtask fuzz round_trip`");
}
