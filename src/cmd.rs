//! Running external commands with a time limit, and finding programs on PATH.

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The first executable called `name` on PATH.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
}

/// Why a command gave no output.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// It could not start (not found, not executable).
    NotRun,
    /// It ran past the time limit and was killed; it may work next time.
    TimedOut,
}

fn reader(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = pipe.read_to_end(&mut s);
        let _ = tx.send(s);
    });
    rx
}

/// Runs `program args` in `cwd`; gives up (and kills it) after `timeout`. The time limit also
/// covers reading the output, which a background grandchild could otherwise hold open.
pub fn run_checked(
    program: &Path,
    args: &[&str],
    cwd: &Path,
    timeout: Duration,
) -> Result<Output, Failure> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Failure::NotRun)?;
    let out = reader(child.stdout.take().ok_or(Failure::NotRun)?);
    let err = reader(child.stderr.take().ok_or(Failure::NotRun)?);
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::TimedOut);
            }
        }
    };
    let left = || deadline.saturating_duration_since(Instant::now());
    let stdout = out.recv_timeout(left()).map_err(|_| Failure::TimedOut)?;
    let stderr = err.recv_timeout(left()).map_err(|_| Failure::TimedOut)?;
    Ok(Output {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        success: status.success(),
    })
}

pub fn run(program: &Path, args: &[&str], cwd: &Path, timeout: Duration) -> Option<Output> {
    run_checked(program, args, cwd, timeout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, timeout: Duration) -> Result<Output, Failure> {
        run_checked(
            &which("sh").unwrap(),
            &["-c", script],
            Path::new("/"),
            timeout,
        )
    }

    #[test]
    fn runs_and_times_out() {
        let out = sh("echo hi; echo err >&2", Duration::from_secs(5)).unwrap();
        assert_eq!(out.stdout, "hi\n");
        assert_eq!(out.stderr, "err\n");
        assert!(out.success);
        let start = Instant::now();
        assert_eq!(
            sh("sleep 5", Duration::from_millis(50)).err(),
            Some(Failure::TimedOut)
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_grandchild_holding_the_pipe_does_not_hang() {
        let start = Instant::now();
        let r = sh("sleep 3 & echo started", Duration::from_millis(300));
        assert_eq!(r.err(), Some(Failure::TimedOut));
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
