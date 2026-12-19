//! Helpers: a temporary working directory, the test keys of the library, running the binary with a
//! controlled environment (no key of the user is ever read).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A temporary directory, removed when dropped. It is also the `HOME` of the binary.
pub(crate) struct Workspace {
    pub(crate) dir: PathBuf,
}

impl Workspace {
    pub(crate) fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sops-mini-cli-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub(crate) fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.path(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, content).unwrap();
        path
    }

    pub(crate) fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }

    /// Runs `sops-mini` in this directory, with `key` (a test key name) as the only age identity.
    pub(crate) fn run(
        &self,
        key: Option<&str>,
        arguments: &[&str],
        extra_env: &[(&str, &str)],
    ) -> Output {
        self.run_with_input(key, arguments, extra_env, "")
    }

    pub(crate) fn run_with_input(
        &self,
        key: Option<&str>,
        arguments: &[&str],
        extra_env: &[(&str, &str)],
        input: &str,
    ) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sops-mini"));
        command
            .args(arguments)
            .current_dir(&self.dir)
            .env_clear()
            .env("HOME", &self.dir)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Coverage: the instrumented binary writes its profile where `cargo llvm-cov` says
        // (`LLVM_PROFILE_FILE`); without it, the code run in the binary would count as not covered.
        for (name, value) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("LLVM_PROFILE") {
                command.env(name, value);
            }
        }
        if let Some(key) = key {
            command.env("SOPS_AGE_KEY_FILE", key_file(key));
        }
        for (name, value) in extra_env {
            command.env(name, value);
        }
        let mut child = command.spawn().unwrap();
        {
            use std::io::Write as _;
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(input.as_bytes()).unwrap();
        }
        child.wait_with_output().unwrap()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Test key file of the library crate.
pub(crate) fn key_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../sops-mini/tests/keys")
        .join(format!("{name}.txt"))
}

/// Public key of a test key file.
pub(crate) fn recipient(name: &str) -> String {
    fs::read_to_string(key_file(name))
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("# public key: "))
        .unwrap()
        .to_owned()
}

pub(crate) fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub(crate) fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Asserts success, showing stderr otherwise.
pub(crate) fn assert_success(output: &Output) {
    assert!(output.status.success(), "failed: {}", stderr(output));
}
