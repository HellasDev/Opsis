use std::path::PathBuf;
use std::time::SystemTime;

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
    QueryDosDeviceW,
};
use windows_sys::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
    DRIVE_UNKNOWN,
};

use crate::core::{
    FileSystemId, FileSystemInfo, FileSystemKind, PlatformError, Snapshot, StorageCapabilities,
    Support,
};

use super::super::traits::StorageProvider;

pub(super) struct WindowsStorageProvider;

impl WindowsStorageProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

impl StorageProvider for WindowsStorageProvider {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            filesystems: Support::Partial,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError> {
        let roots = logical_drives()?;
        let mut items = Vec::new();
        for root in roots {
            let drive_type = drive_type(&root);
            if drive_type == DRIVE_NO_ROOT_DIR || drive_type == DRIVE_UNKNOWN {
                continue;
            }
            let mount = wide_to_string(&root);
            let device = query_dos_device(&root);
            let kind = classify_drive(drive_type, &device);
            let (label, fs_type) = volume_information(&root);
            let capacity = disk_space(&root);
            let source = if kind == FileSystemKind::Remote {
                device.or(label)
            } else {
                label.or(device)
            };
            items.push(FileSystemInfo {
                id: FileSystemId::new(format!("windows-drive:{mount}")),
                mount_point: PathBuf::from(mount),
                source,
                fs_type,
                kind,
                is_read_only: None,
                total_bytes: capacity.map(|c| c.total),
                used_bytes: capacity.map(|c| c.used),
                free_bytes: capacity.map(|c| c.free),
                available_bytes: capacity.map(|c| c.available),
            });
        }
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

#[derive(Clone, Copy)]
struct Capacity {
    total: u64,
    free: u64,
    available: u64,
    used: u64,
}

fn logical_drives() -> Result<Vec<Vec<u16>>, PlatformError> {
    // SAFETY: Null/zero is the documented size probe for logical drive roots.
    let required = unsafe { GetLogicalDriveStringsW(0, std::ptr::null_mut()) };
    if required == 0 {
        return Err(last_error("enumerating logical drives"));
    }
    let mut buffer = vec![0u16; required as usize + 1];
    // SAFETY: The buffer has the requested length and remains live for the call.
    let written = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if written == 0 {
        return Err(last_error("enumerating logical drives"));
    }
    let mut roots = Vec::new();
    let mut start = 0usize;
    for index in 0..=written as usize {
        if buffer.get(index).copied().unwrap_or(0) != 0 {
            continue;
        }
        if index > start {
            roots.push(buffer[start..index].to_vec());
        }
        start = index + 1;
        if start > written as usize {
            break;
        }
    }
    Ok(roots)
}

fn drive_type(root: &[u16]) -> u32 {
    let mut root = root.to_vec();
    root.push(0);
    // SAFETY: root is a NUL-terminated drive root.
    unsafe { GetDriveTypeW(root.as_ptr()) }
}

fn query_dos_device(root: &[u16]) -> Option<String> {
    let mut name: Vec<u16> = root.iter().copied().take_while(|unit| *unit != 0).collect();
    while name.last().is_some_and(|unit| *unit == b'\\' as u16) {
        name.pop();
    }
    name.push(0);
    let mut target = vec![0u16; 1024];
    // SAFETY: Both buffers are live and NUL-terminated within their lengths.
    let written =
        unsafe { QueryDosDeviceW(name.as_ptr(), target.as_mut_ptr(), target.len() as u32) };
    (written > 0)
        .then(|| wide_to_string(&target[..written as usize]))
        .filter(|s| !s.is_empty())
}

fn volume_information(root: &[u16]) -> (Option<String>, Option<String>) {
    let mut root = root.to_vec();
    root.push(0);
    let mut volume_name = vec![0u16; 261];
    let mut fs_name = vec![0u16; 261];
    // SAFETY: Optional pointer arguments may be null; buffers are writable and
    // sized as documented by GetVolumeInformationW.
    let ok = unsafe {
        GetVolumeInformationW(
            root.as_ptr(),
            volume_name.as_mut_ptr(),
            volume_name.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs_name.as_mut_ptr(),
            fs_name.len() as u32,
        )
    };
    if ok == 0 {
        return (None, None);
    }
    let label = wide_to_string(&volume_name);
    let fs = wide_to_string(&fs_name);
    (
        (!label.is_empty()).then_some(label),
        (!fs.is_empty()).then_some(fs),
    )
}

fn disk_space(root: &[u16]) -> Option<Capacity> {
    let mut root = root.to_vec();
    root.push(0);
    let mut available = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    // SAFETY: root is NUL-terminated and all output pointers are valid.
    let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut available, &mut total, &mut free) };
    if ok == 0 || total == 0 {
        return None;
    }
    let free = free.min(total);
    Some(Capacity {
        total,
        free,
        available: available.min(free),
        used: total.saturating_sub(free),
    })
}

fn classify_drive(drive_type: u32, device: &Option<String>) -> FileSystemKind {
    let device = device.as_deref().unwrap_or("").to_ascii_lowercase();
    if drive_type == DRIVE_REMOTE
        || device.contains("lanmanredirector")
        || device.contains("mup")
        || device.contains("winfsp")
        || device.contains("dokan")
        || device.contains("sshfs")
    {
        FileSystemKind::Remote
    } else if drive_type == DRIVE_RAMDISK || device.starts_with("\\??\\") {
        FileSystemKind::Pseudo
    } else if matches!(drive_type, DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_CDROM) {
        FileSystemKind::Local
    } else {
        FileSystemKind::Unknown
    }
}

fn wide_to_string(wide: &[u16]) -> String {
    let end = wide
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

fn last_error(operation: &'static str) -> PlatformError {
    PlatformError::unavailable(operation, std::io::Error::last_os_error().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapped_network_and_virtual_drives_are_classified() {
        assert_eq!(classify_drive(DRIVE_REMOTE, &None), FileSystemKind::Remote);
        assert_eq!(
            classify_drive(DRIVE_FIXED, &Some(r"\Device\WinFsp.Disk\sshfs".to_owned())),
            FileSystemKind::Remote
        );
        assert_eq!(classify_drive(DRIVE_RAMDISK, &None), FileSystemKind::Pseudo);
        assert_eq!(
            classify_drive(DRIVE_FIXED, &Some(r"\??\C:\folder".to_owned())),
            FileSystemKind::Pseudo
        );
        assert_eq!(
            classify_drive(DRIVE_FIXED, &Some(r"\Device\HarddiskVolume3".to_owned())),
            FileSystemKind::Local
        );
        assert_eq!(
            classify_drive(DRIVE_REMOVABLE, &None),
            FileSystemKind::Local
        );
    }
}
