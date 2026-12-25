use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::core::{
    ErrorKind, LogCapabilities, LogCursor, LogEntry, LogLevel, LogPage, LogSource, LogSourceId,
    PlatformError, Support,
};

use super::super::command::run_bounded;
use super::super::traits::LogProvider;

const MAX_LINES: usize = 500;
const MAX_SOURCES: usize = 128;
const MAX_OUTPUT: usize = 8 * 1024 * 1024;
const MAX_MESSAGE_CHARS: usize = 4096;
const MAX_MESSAGE_BYTES: usize = 16 * 1024;
const MAX_FIELD_CHARS: usize = 512;
const JOURNAL_TIMEOUT: Duration = Duration::from_secs(5);
const JOURNALCTL_CANDIDATES: [&str; 4] = [
    "/usr/bin/journalctl",
    "/bin/journalctl",
    "/usr/local/bin/journalctl",
    "/run/current-system/sw/bin/journalctl",
];
const JSON_FIELDS: &str = "__REALTIME_TIMESTAMP,__CURSOR,PRIORITY,_SYSTEMD_UNIT,_SYSTEMD_USER_UNIT,UNIT,USER_UNIT,SYSLOG_IDENTIFIER,_COMM,MESSAGE";
const DISCOVERY_FIELDS: &str = "_SYSTEMD_UNIT,_SYSTEMD_USER_UNIT,UNIT,USER_UNIT";

pub(super) struct LinuxJournalProvider {
    capabilities: LogCapabilities,
}

impl LinuxJournalProvider {
    pub(super) fn new() -> Self {
        Self {
            capabilities: LogCapabilities {
                read: Support::Supported,
                follow: Support::Supported,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JournalSource {
    All,
    Kernel,
    Unit(String),
    UserAll,
    UserUnit(String),
}

impl LogProvider for LinuxJournalProvider {
    fn capabilities(&self) -> LogCapabilities {
        self.capabilities
    }

    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError> {
        let journalctl = match journalctl_path() {
            Ok(path) => path,
            Err(error) => {
                self.capabilities.read = Support::Unavailable;
                self.capabilities.follow = Support::Unavailable;
                return Err(error);
            }
        };
        let mut sources = vec![
            LogSource {
                id: LogSourceId::new("journal:all"),
                label: "All journal".to_owned(),
            },
            LogSource {
                id: LogSourceId::new("journal:kernel"),
                label: "Kernel journal".to_owned(),
            },
        ];
        let system_units = discover_manager_units(&journalctl, false)
            .map(|output| discover_units(&output, false))
            .unwrap_or_default();
        let user_units = discover_manager_units(&journalctl, true)
            .map(|output| discover_units(&output, true))
            .ok();
        // Reserve the general user-journal source before filling the remaining
        // bounded slots with per-unit entries.
        if user_units.is_some() && sources.len() < MAX_SOURCES {
            sources.push(LogSource {
                id: LogSourceId::new("journal:user-all"),
                label: "User journal".to_owned(),
            });
        }
        for unit in system_units {
            if sources.len() >= MAX_SOURCES {
                break;
            }
            sources.push(LogSource {
                id: LogSourceId::new(format!("journal:unit:{unit}")),
                label: format!("Unit · {unit}"),
            });
        }
        if let Some(units) = user_units {
            for unit in units {
                if sources.len() >= MAX_SOURCES {
                    break;
                }
                sources.push(LogSource {
                    id: LogSourceId::new(format!("journal:user-unit:{unit}")),
                    label: format!("User unit · {unit}"),
                });
            }
        }
        Ok(sources)
    }

    fn read(
        &mut self,
        source: &LogSourceId,
        after: Option<&LogCursor>,
        max_lines: usize,
    ) -> Result<LogPage, PlatformError> {
        let parsed_source = parse_source_id(source.as_str())?;
        if let Some(cursor) = after
            && (cursor.as_str().is_empty()
                || cursor.as_str().len() > 2048
                || cursor.as_str().contains('\0'))
        {
            return Err(PlatformError::invalid_data(
                "reading Linux journal",
                "journal cursor is empty, oversized or contains a NUL",
            ));
        }
        let journalctl = match journalctl_path() {
            Ok(path) => path,
            Err(error) => {
                self.capabilities.read = Support::Unavailable;
                self.capabilities.follow = Support::Unavailable;
                return Err(error);
            }
        };
        let limit = max_lines.clamp(1, MAX_LINES);
        let mut reset = false;
        let output = if let Some(cursor) = after {
            let args = journal_args(&parsed_source, limit, Some(cursor.as_str()));
            match run_bounded(
                &journalctl,
                &args,
                JOURNAL_TIMEOUT,
                MAX_OUTPUT,
                "Linux journal",
                "journalctl",
            ) {
                Ok(output) => output,
                Err(error)
                    if error.kind != ErrorKind::TimedOut
                        && (error.message.to_ascii_lowercase().contains("cursor")
                            || error.message.to_ascii_lowercase().contains("seek")) =>
                {
                    reset = true;
                    let args = journal_args(&parsed_source, limit, None);
                    run_bounded(
                        &journalctl,
                        &args,
                        JOURNAL_TIMEOUT,
                        MAX_OUTPUT,
                        "Linux journal",
                        "journalctl",
                    )?
                }
                Err(error) => return Err(error),
            }
        } else {
            let args = journal_args(&parsed_source, limit, None);
            run_bounded(
                &journalctl,
                &args,
                JOURNAL_TIMEOUT,
                MAX_OUTPUT,
                "Linux journal",
                "journalctl",
            )?
        };
        let text = std::str::from_utf8(&output).map_err(|error| {
            PlatformError::invalid_data("parsing Linux journal", error.to_string())
        })?;
        let mut entries = parse_journal_json(text)?;
        if entries.len() > limit {
            entries.drain(..entries.len() - limit);
        }
        let next_cursor = entries
            .last()
            .and_then(|entry| entry.record_id.clone())
            .map(LogCursor::new)
            .or_else(|| (!reset).then(|| after.cloned()).flatten());
        Ok(LogPage {
            source: source.clone(),
            entries,
            captured_at: SystemTime::now(),
            next_cursor,
            reset,
        })
    }
}

fn journalctl_path() -> Result<PathBuf, PlatformError> {
    JOURNALCTL_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
        .ok_or_else(|| {
            PlatformError::unavailable(
                "Linux journal",
                "journalctl was not found in the trusted system binary paths",
            )
        })
}

fn discover_manager_units(
    journalctl: &std::path::Path,
    user: bool,
) -> Result<Vec<u8>, PlatformError> {
    let args = discovery_args(user);
    run_bounded(
        journalctl,
        &args,
        JOURNAL_TIMEOUT,
        MAX_OUTPUT,
        "Linux journal",
        "journalctl",
    )
}

fn discovery_args(user: bool) -> Vec<String> {
    vec![
        if user { "--user" } else { "--system" }.to_owned(),
        "--no-pager".to_owned(),
        "--output=json".to_owned(),
        format!("--output-fields={DISCOVERY_FIELDS}"),
        "-n".to_owned(),
        "2000".to_owned(),
    ]
}

fn parse_source_id(value: &str) -> Result<JournalSource, PlatformError> {
    match value {
        "journal:all" => Ok(JournalSource::All),
        "journal:kernel" => Ok(JournalSource::Kernel),
        "journal:user-all" => Ok(JournalSource::UserAll),
        value => {
            let (unit, user) = if let Some(unit) = value.strip_prefix("journal:unit:") {
                (unit, false)
            } else if let Some(unit) = value.strip_prefix("journal:user-unit:") {
                (unit, true)
            } else {
                return Err(PlatformError::invalid_data(
                    "Linux journal",
                    "unknown journal source id",
                ));
            };
            if !valid_unit_name(unit) {
                return Err(PlatformError::invalid_data(
                    "Linux journal",
                    "journal unit name contains unsupported characters",
                ));
            }
            Ok(if user {
                JournalSource::UserUnit(unit.to_owned())
            } else {
                JournalSource::Unit(unit.to_owned())
            })
        }
    }
}

fn valid_unit_name(unit: &str) -> bool {
    !unit.is_empty()
        && !unit.starts_with('-')
        && unit.len() <= 256
        && unit.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'_' | b'.' | b'@' | b'\\' | b'-')
        })
}

fn journal_args(source: &JournalSource, limit: usize, after: Option<&str>) -> Vec<String> {
    let mut args = Vec::new();
    if matches!(source, JournalSource::UserAll | JournalSource::UserUnit(_)) {
        args.push("--user".to_owned());
    }
    args.extend([
        "--no-pager".to_owned(),
        "--output=json".to_owned(),
        format!("--output-fields={JSON_FIELDS}"),
        "-n".to_owned(),
        limit.to_string(),
    ]);
    if let Some(cursor) = after {
        args.push(format!("--after-cursor={cursor}"));
    }
    match source {
        JournalSource::All => {}
        JournalSource::Kernel => args.push("--dmesg".to_owned()),
        JournalSource::Unit(unit) => args.push(format!("--unit={unit}")),
        JournalSource::UserAll => {}
        JournalSource::UserUnit(unit) => args.push(format!("--user-unit={unit}")),
    }
    args
}

fn discover_units(output: &[u8], user: bool) -> BTreeSet<String> {
    let text = String::from_utf8_lossy(output);
    let keys = if user {
        ["_SYSTEMD_USER_UNIT", "USER_UNIT"]
    } else {
        ["_SYSTEMD_UNIT", "UNIT"]
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|record| {
            keys.iter()
                .find_map(|key| record.get(*key))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .filter(|unit| valid_unit_name(unit))
        .collect()
}

fn parse_journal_json(text: &str) -> Result<Vec<LogEntry>, PlatformError> {
    let mut entries = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let value = serde_json::from_str::<Value>(line).map_err(|error| {
            PlatformError::invalid_data("parsing Linux journal", error.to_string())
        })?;
        let object = value.as_object().ok_or_else(|| {
            PlatformError::invalid_data("parsing Linux journal", "journal record is not an object")
        })?;
        let cursor = object
            .get("__CURSOR")
            .and_then(Value::as_str)
            .filter(|cursor| !cursor.is_empty() && cursor.len() <= 2048)
            .ok_or_else(|| {
                PlatformError::invalid_data(
                    "parsing Linux journal",
                    "journal record is missing a valid __CURSOR",
                )
            })?;
        let timestamp = object
            .get("__REALTIME_TIMESTAMP")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<u64>().ok())
            .and_then(|micros| UNIX_EPOCH.checked_add(Duration::from_micros(micros)));
        let priority = object
            .get("PRIORITY")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<u8>().ok());
        let provider = object
            .get("_SYSTEMD_UNIT")
            .and_then(Value::as_str)
            .or_else(|| object.get("_SYSTEMD_USER_UNIT").and_then(Value::as_str))
            .or_else(|| object.get("UNIT").and_then(Value::as_str))
            .or_else(|| object.get("USER_UNIT").and_then(Value::as_str))
            .or_else(|| object.get("SYSLOG_IDENTIFIER").and_then(Value::as_str))
            .or_else(|| object.get("_COMM").and_then(Value::as_str))
            .map(|value| truncate_field(value, MAX_FIELD_CHARS));
        let (message, truncated) = object
            .get("MESSAGE")
            .map(journal_message)
            .unwrap_or_default();
        entries.push(LogEntry {
            timestamp,
            level: journal_level(priority),
            provider,
            event_id: None,
            record_id: Some(cursor.to_owned()),
            message,
            truncated,
        });
    }
    Ok(entries)
}

fn journal_message(value: &Value) -> (String, bool) {
    let message = match value {
        Value::String(text) => text.clone(),
        Value::Array(bytes) => {
            let bytes = bytes
                .iter()
                .take(MAX_MESSAGE_BYTES)
                .filter_map(Value::as_u64)
                .filter_map(|byte| u8::try_from(byte).ok())
                .collect::<Vec<_>>();
            String::from_utf8_lossy(&bytes).into_owned()
        }
        _ => String::new(),
    };
    let truncated = message.chars().count() > MAX_MESSAGE_CHARS;
    (truncate_field(&message, MAX_MESSAGE_CHARS), truncated)
}

fn truncate_field(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    value.chars().take(max_chars).collect()
}

fn journal_level(priority: Option<u8>) -> LogLevel {
    match priority {
        Some(0..=2) => LogLevel::Critical,
        Some(3) => LogLevel::Error,
        Some(4) => LogLevel::Warning,
        Some(5 | 6) => LogLevel::Information,
        Some(7) => LogLevel::Verbose,
        _ => LogLevel::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{"__REALTIME_TIMESTAMP":"1798121716000000","__CURSOR":"s=abc;i=1","PRIORITY":"3","_SYSTEMD_UNIT":"demo.service","SYSLOG_IDENTIFIER":"demo","_COMM":"demo","MESSAGE":"request failed"}
{"__REALTIME_TIMESTAMP":"1798121717000000","__CURSOR":"s=abc;i=2","PRIORITY":"6","SYSLOG_IDENTIFIER":"kernel","MESSAGE":[104,101,108,108,111]}
"#;
    const USER_FIXTURE: &str = r#"{"__REALTIME_TIMESTAMP":"1798121718000000","__CURSOR":"s=def;i=3","PRIORITY":"4","_SYSTEMD_USER_UNIT":"dev-api.service","SYSLOG_IDENTIFIER":"dev-api","MESSAGE":"user unit warning"}
"#;

    #[test]
    fn journal_json_maps_structured_fields_and_binary_message() {
        let entries = parse_journal_json(FIXTURE).expect("fixture journal");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(entries[0].provider.as_deref(), Some("demo.service"));
        assert_eq!(entries[0].record_id.as_deref(), Some("s=abc;i=1"));
        assert_eq!(entries[0].message, "request failed");
        assert!(!entries[0].truncated);
        assert_eq!(entries[1].level, LogLevel::Information);
        assert_eq!(entries[1].provider.as_deref(), Some("kernel"));
        assert_eq!(entries[1].message, "hello");
    }

    #[test]
    fn unit_discovery_is_bounded_and_rejects_unsafe_ids() {
        let fixture = r#"{"_SYSTEMD_UNIT":"nginx.service"}
{"_SYSTEMD_UNIT":"demo@blue.service"}
{"_SYSTEMD_UNIT":"bad service"}
{"_SYSTEMD_UNIT":"demo@blue.service"}
"#;
        let units = discover_units(fixture.as_bytes(), false);
        assert_eq!(
            units.into_iter().collect::<Vec<_>>(),
            vec!["demo@blue.service", "nginx.service"]
        );
        assert!(parse_source_id("journal:unit:nginx.service").is_ok());
        assert!(parse_source_id("journal:unit:bad service").is_err());
        assert!(parse_source_id("journal:unit:--help").is_err());
    }

    #[test]
    fn user_sources_use_user_manager_args_and_user_unit_fields() {
        assert!(matches!(
            parse_source_id("journal:user-all"),
            Ok(JournalSource::UserAll)
        ));
        assert!(matches!(
            parse_source_id("journal:user-unit:dev-api.service"),
            Ok(JournalSource::UserUnit(unit)) if unit == "dev-api.service"
        ));
        assert!(parse_source_id("journal:user-unit:bad service").is_err());

        let args = journal_args(
            &JournalSource::UserUnit("dev-api.service".to_owned()),
            30,
            Some("s=def;i=2"),
        );
        assert!(args.contains(&"--user".to_owned()));
        assert!(args.contains(&"--user-unit=dev-api.service".to_owned()));
        assert!(args.contains(&"--after-cursor=s=def;i=2".to_owned()));

        let discovery = discovery_args(true);
        assert!(discovery.contains(&"--user".to_owned()));
        assert!(
            discovery
                .iter()
                .any(|arg| arg.contains("_SYSTEMD_USER_UNIT") && arg.contains("USER_UNIT"))
        );
        let system_discovery = discovery_args(false);
        assert!(system_discovery.contains(&"--system".to_owned()));
    }

    #[test]
    fn journal_args_are_explicit_cursor_and_filter_arguments() {
        let args = journal_args(
            &JournalSource::Unit("demo.service".to_owned()),
            25,
            Some("s=abc;i=7"),
        );
        assert!(args.contains(&"--after-cursor=s=abc;i=7".to_owned()));
        assert!(args.contains(&"--unit=demo.service".to_owned()));
        assert!(!args.contains(&"--user".to_owned()));
        assert!(args.contains(&"25".to_owned()));
    }

    #[test]
    fn user_records_keep_the_trusted_user_unit_as_provider() {
        let entries = parse_journal_json(USER_FIXTURE).expect("user journal fixture");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, LogLevel::Warning);
        assert_eq!(entries[0].provider.as_deref(), Some("dev-api.service"));
        assert_eq!(entries[0].record_id.as_deref(), Some("s=def;i=3"));
        assert_eq!(entries[0].message, "user unit warning");
    }

    #[test]
    fn malformed_or_cursorless_records_are_rejected() {
        assert!(parse_journal_json("not json").is_err());
        assert!(parse_journal_json(r#"{"MESSAGE":"no cursor"}"#).is_err());
    }
}
