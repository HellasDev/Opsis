use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::core::{ErrorKind, PlatformError};

const MAX_ERROR_OUTPUT: usize = 64 * 1024;

/// Run a trusted absolute executable directly, capture bounded output, enforce
/// a hard deadline and report native failures without a shell or inherited TTY.
pub(crate) fn run_bounded(
    executable: &Path,
    args: &[String],
    timeout: Duration,
    max_output: usize,
    operation: &'static str,
    executable_name: &'static str,
) -> Result<Vec<u8>, PlatformError> {
    let mut child = Command::new(executable)
        .args(args)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("SYSTEMD_PAGER", "cat")
        .env("SYSTEMD_COLORS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| spawn_error(operation, error))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| PlatformError::unavailable(operation, "stdout unavailable"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| PlatformError::unavailable(operation, "stderr unavailable"))?;
    let stdout_reader = std::thread::spawn(move || capture_bounded(stdout, max_output));
    let stderr_reader = std::thread::spawn(move || capture_bounded(stderr, MAX_ERROR_OUTPUT));
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(PlatformError::new(
                    ErrorKind::TimedOut,
                    operation,
                    format!("{executable_name} exceeded its deadline"),
                ));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                return Err(PlatformError::unavailable(operation, error.to_string()));
            }
        }
    };
    let (stdout, stdout_truncated) = stdout_reader
        .join()
        .map_err(|_| PlatformError::internal(operation, "stdout reader panicked"))?;
    let (stderr, _) = stderr_reader
        .join()
        .map_err(|_| PlatformError::internal(operation, "stderr reader panicked"))?;
    if stdout_truncated {
        return Err(PlatformError::unavailable(
            operation,
            format!("{executable_name} output exceeded its safety limit"),
        ));
    }
    if status.success() {
        return Ok(stdout);
    }
    let diagnostic = String::from_utf8_lossy(&stderr);
    let message = diagnostic.lines().next().unwrap_or("command failed").trim();
    let lower = message.to_ascii_lowercase();
    if lower.contains("permission denied")
        || lower.contains("access denied")
        || lower.contains("interactive authentication required")
        || lower.contains("operation not permitted")
    {
        return Err(PlatformError::permission_denied(
            operation,
            "this account is not permitted; Opsis will not elevate or request credentials",
        ));
    }
    Err(PlatformError::unavailable(
        operation,
        format!("{executable_name} exited with {status}: {message}"),
    ))
}

fn spawn_error(operation: &'static str, error: std::io::Error) -> PlatformError {
    if error.kind() == std::io::ErrorKind::NotFound {
        PlatformError::unavailable(operation, "trusted executable is unavailable")
    } else if error.kind() == std::io::ErrorKind::PermissionDenied {
        PlatformError::permission_denied(operation, error.to_string())
    } else {
        PlatformError::unavailable(operation, error.to_string())
    }
}

fn capture_bounded(mut input: impl Read, limit: usize) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut buffer = [0u8; 8192];
    loop {
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                if kept.len() < limit {
                    let remaining = limit - kept.len();
                    kept.extend_from_slice(&buffer[..read.min(remaining)]);
                }
                if kept.len() >= limit {
                    truncated = true;
                }
            }
        }
    }
    (kept, truncated)
}
