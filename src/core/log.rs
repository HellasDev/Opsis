use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogSourceId(String);

impl LogSourceId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSource {
    pub id: LogSourceId,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp: Option<SystemTime>,
    pub level: LogLevel,
    pub provider: Option<String>,
    pub event_id: Option<String>,
    /// Native record identity when the source exposes one. It is data for
    /// inspection, never interpreted as a cross-source identity.
    pub record_id: Option<String>,
    /// Message payload only. Presentation combines the structured fields.
    pub message: String,
    /// Provider bounded the native payload; the UI makes that limit visible.
    pub truncated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevel {
    Critical,
    Error,
    Warning,
    Information,
    Verbose,
    #[default]
    Unknown,
}

impl LogLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Critical => "CRITICAL",
            Self::Error => "ERROR",
            Self::Warning => "WARNING",
            Self::Information => "INFO",
            Self::Verbose => "VERBOSE",
            Self::Unknown => "UNKNOWN",
        }
    }
}

/// Opaque continuation token. Only the provider that created it may interpret it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogCursor(String);

impl LogCursor {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogPage {
    pub source: LogSourceId,
    pub entries: Vec<LogEntry>,
    pub captured_at: SystemTime,
    pub next_cursor: Option<LogCursor>,
    /// A requested cursor was invalid; entries are a fresh tail.
    pub reset: bool,
}
