use std::ffi::CStr;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::core::{
    FileSystemId, FileSystemInfo, FileSystemKind, PlatformError, Snapshot, StorageCapabilities,
    Support,
};

use super::super::traits::StorageProvider;

pub(super) struct MacStorageProvider;

impl MacStorageProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

impl StorageProvider for MacStorageProvider {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            filesystems: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError> {
        let mounts = read_mounts()?;
        let items = mounts
            .into_iter()
            .map(|mount| {
                let mount_point = c_string(&mount.f_mntonname);
                let source = c_string(&mount.f_mntfromname);
                let fs_type = c_string(&mount.f_fstypename);
                let kind = classify_filesystem(
                    &fs_type,
                    &source,
                    (mount.f_flags & libc::MNT_LOCAL as u32) != 0,
                );
                let block_size = mount.f_bsize as u64;
                let total = mount.f_blocks.saturating_mul(block_size);
                let free = mount.f_bfree.saturating_mul(block_size).min(total);
                let available = mount.f_bavail.saturating_mul(block_size).min(free);
                let has_capacity = total > 0;
                FileSystemInfo {
                    id: FileSystemId::new(format!("macos-mount:{mount_point}|{source}")),
                    mount_point: PathBuf::from(&mount_point),
                    source: (!source.is_empty()).then_some(source),
                    fs_type: (!fs_type.is_empty()).then_some(fs_type),
                    kind,
                    is_read_only: Some((mount.f_flags & libc::MNT_RDONLY as u32) != 0),
                    total_bytes: has_capacity.then_some(total),
                    used_bytes: has_capacity.then_some(total.saturating_sub(free)),
                    free_bytes: has_capacity.then_some(free),
                    available_bytes: has_capacity.then_some(available),
                }
            })
            .collect();
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

fn read_mounts() -> Result<Vec<libc::statfs>, PlatformError> {
    // SAFETY: A null buffer with zero size asks getfsstat for the needed count.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count < 0 {
        return Err(PlatformError::unavailable(
            "storage",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    let mut mounts = vec![unsafe { std::mem::zeroed::<libc::statfs>() }; count as usize + 8];
    let bytes = mounts
        .len()
        .saturating_mul(std::mem::size_of::<libc::statfs>());
    // SAFETY: mounts owns a sufficiently sized, properly aligned statfs buffer.
    let written = unsafe {
        libc::getfsstat(
            mounts.as_mut_ptr(),
            i32::try_from(bytes).unwrap_or(i32::MAX),
            libc::MNT_NOWAIT,
        )
    };
    if written < 0 {
        return Err(PlatformError::unavailable(
            "storage",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    mounts.truncate(written as usize);
    Ok(mounts)
}

fn c_string(raw: &[libc::c_char]) -> String {
    // SAFETY: macOS mount tables are NUL-terminated fixed-size C strings.
    let text = unsafe { CStr::from_ptr(raw.as_ptr()) }.to_string_lossy();
    if text == "/" {
        "/".to_owned()
    } else {
        text.trim_end_matches('/').to_owned()
    }
}

fn classify_filesystem(fs_type: &str, source: &str, local_flag: bool) -> FileSystemKind {
    let fs = fs_type.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    if matches!(
        fs.as_str(),
        "nfs" | "smbfs" | "cifs" | "afpfs" | "webdav" | "ftp"
    ) || source.starts_with("//")
        || source.contains('@') && source.contains(':')
    {
        return FileSystemKind::Remote;
    }
    if matches!(fs.as_str(), "devfs" | "autofs" | "nullfs" | "fdesc") {
        return FileSystemKind::Pseudo;
    }
    if local_flag
        || matches!(
            fs.as_str(),
            "apfs" | "hfs" | "exfat" | "msdos" | "ntfs" | "ufs" | "zfs"
        )
    {
        FileSystemKind::Local
    } else {
        FileSystemKind::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_mount_kinds_include_network_and_pseudo_volumes() {
        assert_eq!(
            classify_filesystem("apfs", "/dev/disk3s1", true),
            FileSystemKind::Local
        );
        assert_eq!(
            classify_filesystem("smbfs", "//user@nas/share", false),
            FileSystemKind::Remote
        );
        assert_eq!(
            classify_filesystem("nfs", "nas:/export", false),
            FileSystemKind::Remote
        );
        assert_eq!(
            classify_filesystem("fuse.sshfs", "me@host:/srv", false),
            FileSystemKind::Remote
        );
        assert_eq!(
            classify_filesystem("macfuse", "me@host:/srv", false),
            FileSystemKind::Remote
        );
        assert_eq!(
            classify_filesystem("devfs", "devfs", true),
            FileSystemKind::Pseudo
        );
    }
}
