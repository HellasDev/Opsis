#![cfg(target_os = "macos")]

use std::ffi::c_char;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct ChildGuard(Option<Child>);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn duplicate(fd: libc::c_int) -> File {
    let duplicated = unsafe { libc::dup(fd) };
    assert!(
        duplicated >= 0,
        "dup failed: {}",
        std::io::Error::last_os_error()
    );
    unsafe { File::from_raw_fd(duplicated) }
}

fn wait_for(output: &Arc<Mutex<Vec<u8>>>, from: usize, needle: &str, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        {
            let captured = output.lock().expect("PTY output lock");
            let text = String::from_utf8_lossy(captured.get(from..).unwrap_or_default());
            if text.contains(needle) {
                return;
            }
        }
        if Instant::now() >= deadline {
            let captured = output.lock().expect("PTY output lock").clone();
            let text = String::from_utf8_lossy(&captured);
            let tail = text
                .chars()
                .rev()
                .take(4_000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>();
            panic!("macOS PTY did not render {needle:?} within {timeout:?}; tail:\n{tail}");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn native_pty_renders_views_help_and_quits_cleanly() {
    let mut master = -1;
    let mut slave = -1;
    let mut size = libc::winsize {
        ws_row: 30,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let opened = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            null_mut::<c_char>(),
            null_mut(),
            &mut size,
        )
    };
    assert_eq!(
        opened,
        0,
        "openpty failed: {}",
        std::io::Error::last_os_error()
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_opsis"));
    command
        .args(["--color", "always", "--unicode", "always"])
        .env("TERM", "xterm-256color")
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::from(duplicate(slave)))
        .stdout(Stdio::from(duplicate(slave)))
        .stderr(Stdio::from(duplicate(slave)));
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn().expect("spawn Opsis in macOS PTY");
    let mut child = ChildGuard(Some(child));
    unsafe {
        libc::close(slave);
    }

    let writer = unsafe { File::from_raw_fd(master) };
    let reader_fd = duplicate(writer.as_raw_fd());
    let output = Arc::new(Mutex::new(Vec::<u8>::new()));
    let reader_output = Arc::clone(&output);
    let reader = thread::spawn(move || {
        let mut reader = reader_fd;
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(read) => reader_output
                    .lock()
                    .expect("PTY output lock")
                    .extend_from_slice(&buffer[..read]),
            }
        }
    });

    let mut writer = writer;
    wait_for(&output, 0, "q quit", Duration::from_secs(10));
    writer.write_all(b"6").expect("send Logs key");
    wait_for(&output, 0, "follow", Duration::from_secs(5));
    writer.write_all(b"?").expect("send Help key");
    wait_for(&output, 0, "All keybinds", Duration::from_secs(5));
    writer.write_all(b"\x1b").expect("close Help");
    thread::sleep(Duration::from_millis(150));
    let before_processes = output.lock().expect("PTY output lock").len();
    writer.write_all(b"2").expect("send Processes key");
    wait_for(
        &output,
        before_processes.saturating_sub(256),
        "PID",
        Duration::from_secs(5),
    );
    writer.write_all(b"q").expect("quit Opsis");

    let status = child
        .0
        .take()
        .expect("child handle")
        .wait()
        .expect("wait for Opsis");
    assert_eq!(status.code(), Some(0), "Opsis PTY quit status: {status}");
    drop(writer);
    reader.join().expect("PTY reader thread");
}
