//! A temporary OpenBao development server for `cargo xtask interop`: `bao server -dev` on a free local
//! port, with a throwaway root token, the Transit engine and the key `transit/keys/sops`. The server is
//! stopped when the value is dropped, so also after a failed test run; on Ctrl-C the terminal sends the
//! interrupt to the whole process group, `bao` included.

use std::env;
use std::fs::File;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::util::{Result, root, succeeds};

/// Server output, relative to the workspace root.
const LOG: &str = "target/openbao-dev.log";

/// Time given to the server to answer.
const STARTUP: Duration = Duration::from_secs(30);

/// A running development server.
pub(crate) struct DevServer {
    child: Child,
    bao: PathBuf,
    /// `http://127.0.0.1:<port>`.
    pub(crate) address: String,
    pub(crate) token: String,
}

/// The `bao` binary: `--bao PATH`, else `$BAO_BIN`, else `bao` on `PATH`.
pub(crate) fn binary(path: Option<&str>) -> Option<PathBuf> {
    let name = if cfg!(windows) { "bao.exe" } else { "bao" };
    path.map(PathBuf::from)
        .or_else(|| env::var_os("BAO_BIN").map(PathBuf::from))
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .map(|directory| directory.join(name))
                .find(|candidate| candidate.is_file())
        })
}

impl DevServer {
    /// Starts the server and prepares the Transit key.
    pub(crate) fn start(bao: &Path) -> Result<Self> {
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let address = format!("http://127.0.0.1:{port}");
        let token = throwaway_token();
        let log = File::create(root().join(LOG))?;
        let child = Command::new(bao)
            .args(["server", "-dev", "-dev-no-store-token"])
            .arg(format!("-dev-listen-address=127.0.0.1:{port}"))
            .arg(format!("-dev-root-token-id={token}"))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        let server = Self {
            child,
            bao: bao.to_path_buf(),
            address,
            token,
        };
        println!(
            "OpenBao development server at {} (log: {LOG})",
            server.address
        );
        server.wait_until_ready()?;
        server.bao_command(&["secrets", "enable", "transit"])?;
        server.bao_command(&["write", "-f", "transit/keys/sops"])?;
        Ok(server)
    }

    fn wait_until_ready(&self) -> Result<()> {
        let deadline = SystemTime::now() + STARTUP;
        while SystemTime::now() < deadline {
            if succeeds(&mut self.command(&["status"])) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(200));
        }
        Err(format!("the OpenBao server did not start, see {LOG}").into())
    }

    fn bao_command(&self, arguments: &[&str]) -> Result<()> {
        if succeeds(&mut self.command(arguments)) {
            Ok(())
        } else {
            Err(format!("`bao {}` failed", arguments.join(" ")).into())
        }
    }

    /// `bao` with the address and token of this server, and no token file of the user.
    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(&self.bao);
        command
            .args(arguments)
            .env("BAO_ADDR", &self.address)
            .env("BAO_TOKEN", &self.token)
            .env_remove("BAO_NAMESPACE");
        command
    }
}

impl Drop for DevServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        println!("OpenBao development server stopped");
    }
}

/// A token for this run only (the server is local and in memory).
fn throwaway_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("xtask-{}-{nanos:x}", std::process::id())
}
