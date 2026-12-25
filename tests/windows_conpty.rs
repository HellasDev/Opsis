#![cfg(windows)]

use std::ffi::{OsString, c_void};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows_sys::Win32::System::Console::{COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList,
    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

struct OwnedHandle(HANDLE);

// A kernel handle is process-wide and safe to close from a different thread.
unsafe impl Send for OwnedHandle {}

impl OwnedHandle {
    fn new(handle: HANDLE) -> Self {
        assert!(!handle.is_null(), "null Win32 handle");
        Self(handle)
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct OwnedPseudoConsole(HPCON);

impl Drop for OwnedPseudoConsole {
    fn drop(&mut self) {
        unsafe {
            ClosePseudoConsole(self.0);
        }
    }
}

fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

fn environment_block() -> Vec<u16> {
    let mut variables = std::env::vars_os()
        .filter(|(key, _)| !key.to_string_lossy().eq_ignore_ascii_case("TERM"))
        .collect::<Vec<(OsString, OsString)>>();
    variables.push((OsString::from("TERM"), OsString::from("xterm-256color")));
    variables.sort_by(|left, right| {
        left.0
            .to_string_lossy()
            .to_ascii_lowercase()
            .cmp(&right.0.to_string_lossy().to_ascii_lowercase())
    });
    let mut block = Vec::new();
    for (key, value) in variables {
        block.extend(key.encode_wide());
        block.push('=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

fn write_input(handle: HANDLE, bytes: &[u8]) {
    let mut written = 0u32;
    let ok = unsafe {
        WriteFile(
            handle,
            bytes.as_ptr(),
            bytes.len() as u32,
            &mut written,
            null_mut(),
        )
    };
    assert_ne!(
        ok,
        0,
        "WriteFile failed: {}",
        std::io::Error::last_os_error()
    );
    assert_eq!(written as usize, bytes.len());
}

fn wait_for(
    output: &Arc<Mutex<Vec<u8>>>,
    process: HANDLE,
    from: usize,
    needle: &str,
    timeout: Duration,
) {
    let deadline = Instant::now() + timeout;
    loop {
        {
            let captured = output.lock().expect("pseudoconsole output lock").clone();
            let text = String::from_utf8_lossy(captured.get(from..).unwrap_or_default());
            if text.contains(needle) {
                return;
            }
        }
        let exited = unsafe { WaitForSingleObject(process, 0) == WAIT_OBJECT_0 };
        if exited {
            let mut code = u32::MAX;
            unsafe {
                assert_ne!(GetExitCodeProcess(process, &mut code), 0);
            }
            let captured = output.lock().expect("pseudoconsole output lock").clone();
            panic!(
                "ConPTY child exited with code {code} before rendering {needle:?}; output length {}",
                captured.len()
            );
        }
        if Instant::now() >= deadline {
            let captured = output.lock().expect("pseudoconsole output lock").clone();
            let text = String::from_utf8_lossy(&captured);
            let tail = text
                .chars()
                .rev()
                .take(4_000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>();
            panic!("ConPTY did not render {needle:?} within {timeout:?}; tail:\n{tail}");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn native_conpty_renders_views_help_and_quits_cleanly() {
    let mut input_read: HANDLE = null_mut();
    let mut input_write: HANDLE = null_mut();
    let mut output_read: HANDLE = null_mut();
    let mut output_write: HANDLE = null_mut();
    unsafe {
        assert_ne!(
            CreatePipe(&mut input_read, &mut input_write, null(), 0),
            0,
            "create ConPTY input pipe: {}",
            std::io::Error::last_os_error()
        );
        assert_ne!(
            CreatePipe(&mut output_read, &mut output_write, null(), 0),
            0,
            "create ConPTY output pipe: {}",
            std::io::Error::last_os_error()
        );
    }
    let input_write = OwnedHandle::new(input_write);
    let output_read = OwnedHandle::new(output_read);

    let mut pseudoconsole: HPCON = 0;
    let created = unsafe {
        CreatePseudoConsole(
            COORD { X: 100, Y: 30 },
            input_read,
            output_write,
            0,
            &mut pseudoconsole,
        )
    };
    assert!(
        created >= 0,
        "CreatePseudoConsole failed: HRESULT {created:#x}"
    );
    let pseudoconsole = OwnedPseudoConsole(pseudoconsole);
    unsafe {
        let _ = CloseHandle(input_read);
        let _ = CloseHandle(output_write);
    }

    let mut attribute_bytes = 0usize;
    unsafe {
        let _ = InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut attribute_bytes);
    }
    assert!(attribute_bytes > 0, "attribute-list size query failed");
    let words = attribute_bytes.div_ceil(size_of::<usize>());
    let mut storage = vec![0usize; words];
    let attributes = storage.as_mut_ptr().cast::<c_void>();
    unsafe {
        assert_ne!(
            InitializeProcThreadAttributeList(attributes, 1, 0, &mut attribute_bytes),
            0,
            "InitializeProcThreadAttributeList: {}",
            std::io::Error::last_os_error()
        );
        assert_ne!(
            UpdateProcThreadAttribute(
                attributes,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                pseudoconsole.0 as *const c_void,
                size_of::<HPCON>(),
                null_mut(),
                null(),
            ),
            0,
            "UpdateProcThreadAttribute: {}",
            std::io::Error::last_os_error()
        );
    }

    let executable = std::path::PathBuf::from(env!("CARGO_BIN_EXE_opsis"));
    let application = wide(executable.as_os_str());
    let mut command = wide(
        format!(
            "\"{}\" --color always --unicode always",
            executable.display()
        )
        .as_ref(),
    );
    let mut environment = environment_block();
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.lpAttributeList = attributes.cast();
    let mut process = PROCESS_INFORMATION::default();
    let spawned = unsafe {
        CreateProcessW(
            application.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
            environment.as_mut_ptr().cast(),
            null(),
            &startup.StartupInfo,
            &mut process,
        )
    };
    unsafe {
        DeleteProcThreadAttributeList(attributes);
    }
    assert_ne!(
        spawned,
        0,
        "CreateProcessW failed: {}",
        std::io::Error::last_os_error()
    );
    let process_handle = OwnedHandle::new(process.hProcess);
    let thread_handle = OwnedHandle::new(process.hThread);
    drop(thread_handle);

    let output = Arc::new(Mutex::new(Vec::<u8>::new()));
    let reader_output = Arc::clone(&output);
    let output_handle = output_read.0 as usize;
    let reader = thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        loop {
            let mut read = 0u32;
            let ok = unsafe {
                ReadFile(
                    output_handle as HANDLE,
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                    &mut read,
                    null_mut(),
                )
            };
            if ok == 0 || read == 0 {
                break;
            }
            reader_output
                .lock()
                .expect("pseudoconsole output lock")
                .extend_from_slice(&buffer[..read as usize]);
        }
    });

    wait_for(
        &output,
        process_handle.0,
        0,
        "╭ Overview",
        Duration::from_secs(10),
    );
    write_input(input_write.0, b"6");
    wait_for(
        &output,
        process_handle.0,
        0,
        "Logs ────",
        Duration::from_secs(5),
    );
    write_input(input_write.0, b"?");
    wait_for(
        &output,
        process_handle.0,
        0,
        "All keybinds",
        Duration::from_secs(5),
    );
    write_input(input_write.0, b"\x1b");
    thread::sleep(Duration::from_millis(150));
    let before_processes = output.lock().expect("pseudoconsole output lock").len();
    write_input(input_write.0, b"2");
    wait_for(
        &output,
        process_handle.0,
        before_processes.saturating_sub(256),
        "CPU%",
        Duration::from_secs(5),
    );
    write_input(input_write.0, b"q");

    let waited = unsafe { WaitForSingleObject(process_handle.0, 5_000) };
    assert_eq!(
        waited, WAIT_OBJECT_0,
        "Opsis did not quit within five seconds"
    );
    let mut exit_code = u32::MAX;
    unsafe {
        assert_ne!(GetExitCodeProcess(process_handle.0, &mut exit_code), 0);
    }
    assert_eq!(exit_code, 0, "Opsis ConPTY quit returned {exit_code}");
    drop(process_handle);
    drop(pseudoconsole);
    reader.join().expect("ConPTY reader thread");
    drop(input_write);
}
