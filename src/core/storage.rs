use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileSystemId(String);

impl FileSystemId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSystemInfo {
    pub id: FileSystemId,
    pub mount_point: PathBuf,
    pub source: Option<String>,
    pub fs_type: Option<String>,
    pub kind: FileSystemKind,
    pub is_read_only: Option<bool>,
    pub total_bytes: Option<u64>,
    pub used_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileSystemKind {
    Local,
    Remote,
    Pseudo,
    Unknown,
}
