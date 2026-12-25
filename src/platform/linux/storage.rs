use std::ffi::CString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::time::SystemTime;

use crate::core::{
    FileSystemId, FileSystemInfo, FileSystemKind, PlatformError, Snapshot, StorageCapabilities,
    Support,
};

use super::super::traits::StorageProvider;

pub(super) struct LinuxStorageProvider;

impl LinuxStorageProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MountEntry {
    id: String,
    mount_point: PathBuf,
    fs_type: String,
    source: String,
    read_only: bool,
    kind: FileSystemKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Capacity {
    total: u64,
    free: u64,
    available: u64,
    used: u64,
    read_only: bool,
}

impl StorageProvider for LinuxStorageProvider {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            filesystems: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError> {
        let text = std::fs::read_to_string("/proc/self/mountinfo")
            .map_err(|error| PlatformError::permission_denied("storage", error.to_string()))?;
        let items = parse_mountinfo(&text)
            .into_iter()
            .map(|mount| {
                let capacity = capacity_for(&mount.mount_point);
                let source = mount.source.trim_matches('"').to_owned();
                FileSystemInfo {
                    id: FileSystemId::new(format!("linux-mount:{}", mount.id)),
                    mount_point: mount.mount_point,
                    source: (!source.is_empty()).then_some(source),
                    fs_type: (!mount.fs_type.is_empty()).then_some(mount.fs_type),
                    kind: mount.kind,
                    is_read_only: Some(mount.read_only || capacity.is_some_and(|c| c.read_only)),
                    total_bytes: capacity.map(|c| c.total),
                    used_bytes: capacity.map(|c| c.used),
                    free_bytes: capacity.map(|c| c.free),
                    available_bytes: capacity.map(|c| c.available),
                }
            })
            .collect();
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 10 {
                return None;
            }
            let separator = fields.iter().position(|field| *field == "-")?;
            let fs_type = fields.get(separator + 1)?.to_string();
            let source = fields.get(separator + 2)?.to_string();
            let mount_options = fields[5];
            let super_options = fields.get(separator + 3).copied().unwrap_or("");
            let read_only = mount_options.split(',').any(|option| option == "ro")
                || super_options.split(',').any(|option| option == "ro");
            let mount_point = PathBuf::from(std::ffi::OsString::from_vec(unescape_mount_field(
                fields[4],
            )));
            Some(MountEntry {
                id: fields[0].to_owned(),
                mount_point,
                kind: classify_filesystem(&fs_type, &source),
                fs_type,
                source,
                read_only,
            })
        })
        .collect()
}

fn unescape_mount_field(value: &str) -> Vec<u8> {
    let bytes = value.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\'
            && index + 3 < bytes.len()
            && bytes[index + 1..=index + 3]
                .iter()
                .all(|byte| (b'0'..=b'7').contains(byte))
        {
            let octal = &bytes[index + 1..=index + 3];
            let decoded = (octal[0] - b'0') * 64 + (octal[1] - b'0') * 8 + (octal[2] - b'0');
            result.push(decoded);
            index += 4;
        } else {
            result.push(bytes[index]);
            index += 1;
        }
    }
    result
}

fn classify_filesystem(fs_type: &str, source: &str) -> FileSystemKind {
    let fs = fs_type.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    if fs == "nfs"
        || fs == "nfs4"
        || fs.starts_with("cifs")
        || fs.starts_with("smb")
        || fs.contains("sshfs")
        || fs == "ceph"
        || fs == "glusterfs"
        || fs == "9p"
        || fs == "afs"
        || fs.starts_with("davfs")
        || fs.contains("rclone")
        || source.starts_with("//")
        || source.contains('@') && source.contains(':')
    {
        return FileSystemKind::Remote;
    }
    const PSEUDO: &[&str] = &[
        "proc",
        "sysfs",
        "devtmpfs",
        "devpts",
        "tmpfs",
        "ramfs",
        "cgroup",
        "cgroup2",
        "pstore",
        "securityfs",
        "debugfs",
        "tracefs",
        "configfs",
        "fusectl",
        "mqueue",
        "hugetlbfs",
        "bpf",
        "autofs",
        "rpc_pipefs",
        "nsfs",
        "binfmt_misc",
        "efivarfs",
    ];
    if PSEUDO.contains(&fs.as_str()) {
        return FileSystemKind::Pseudo;
    }
    const LOCAL: &[&str] = &[
        "ext2", "ext3", "ext4", "xfs", "btrfs", "zfs", "f2fs", "jfs", "reiserfs", "vfat", "fat",
        "exfat", "ntfs", "ntfs3", "fuseblk", "hfsplus", "overlay", "ecryptfs", "squashfs", "erofs",
        "bcachefs",
    ];
    if LOCAL.contains(&fs.as_str()) {
        FileSystemKind::Local
    } else {
        FileSystemKind::Unknown
    }
}

fn capacity_for(path: &std::path::Path) -> Option<Capacity> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `statvfs` is initialized by libc on success and the path is a
    // NUL-terminated string for the duration of the call.
    let mut stats = unsafe { std::mem::zeroed::<libc::statvfs>() };
    // SAFETY: Pointer arguments are valid and owned for the duration of the call.
    if unsafe { libc::statvfs(path.as_ptr(), &mut stats) } != 0 {
        return None;
    }
    let block_size = if stats.f_frsize > 0 {
        stats.f_frsize as u64
    } else {
        stats.f_bsize as u64
    };
    let total = (stats.f_blocks as u64).saturating_mul(block_size);
    if total == 0 {
        return None;
    }
    let free = (stats.f_bfree as u64).saturating_mul(block_size).min(total);
    let available = (stats.f_bavail as u64).saturating_mul(block_size).min(free);
    Some(Capacity {
        total,
        free,
        available,
        used: total.saturating_sub(free),
        read_only: (stats.f_flag & libc::ST_RDONLY) != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mountinfo_handles_remote_pseudo_and_escaped_paths() {
        let fixture = r#"
26 1 0:24 / / rw,relatime - ext4 /dev/nvme0n1p2 rw
27 26 0:45 / /mnt/my\040share rw,relatime - cifs //nas/share rw
28 26 0:46 / /home/me/remote rw,nosuid - fuse.sshfs user@host:/ rw
29 26 0:5 / /proc rw,nosuid - proc proc rw
30 26 0:26 / /tmp rw,nosuid - tmpfs tmpfs rw
"#;
        let entries = parse_mountinfo(fixture);
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].kind, FileSystemKind::Local);
        assert_eq!(entries[1].mount_point, PathBuf::from("/mnt/my share"));
        assert_eq!(entries[1].kind, FileSystemKind::Remote);
        assert_eq!(entries[2].kind, FileSystemKind::Remote);
        assert_eq!(entries[3].kind, FileSystemKind::Pseudo);
        assert_eq!(entries[4].kind, FileSystemKind::Pseudo);
    }
}
