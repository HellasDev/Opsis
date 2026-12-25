use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::core::{
    LogCapabilities, LogCursor, LogEntry, LogLevel, LogPage, LogSource, LogSourceId, PlatformError,
    Support,
};

use super::super::command::run_bounded;
use super::super::traits::LogProvider;

const LOG_EXECUTABLE: &str = "/usr/bin/log";
const MAX_LINES: usize = 500;
const MAX_OUTPUT: usize = 16 * 1024 * 1024;
const MAX_MESSAGE_CHARS: usize = 4096;
const MAX_FIELD_CHARS: usize = 512;
const LOG_TIMEOUT: Duration = Duration::from_secs(8);
const INITIAL_WINDOW: &str = "30s";
const FOLLOW_WINDOW: &str = "10s";
const MAX_REMEMBERED_RECORDS: usize = 10_000;

pub(super) struct MacUnifiedLogProvider {
    seen: HashSet<String>,
    seen_order: VecDeque<String>,
}

impl MacUnifiedLogProvider {
    pub(super) fn new() -> Self {
        Self {
            seen: HashSet::new(),
            seen_order: VecDeque::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MacLogSource {
    All,
    Kernel,
}

impl LogProvider for MacUnifiedLogProvider {
    fn capabilities(&self) -> LogCapabilities {
        LogCapabilities {
            read: Support::Partial,
            follow: Support::Partial,
        }
    }

    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError> {
        if !Path::new(LOG_EXECUTABLE).is_file() {
            return Err(PlatformError::unavailable(
                "macOS Unified Logging",
                "/usr/bin/log is unavailable",
            ));
        }
        Ok(vec![
            LogSource {
                id: LogSourceId::new("macos:all"),
                label: "Recent unified log · 30s".to_owned(),
            },
            LogSource {
                id: LogSourceId::new("macos:kernel"),
                label: "Kernel unified log · 30s".to_owned(),
            },
        ])
    }

    fn read(
        &mut self,
        source: &LogSourceId,
        after: Option<&LogCursor>,
        max_lines: usize,
    ) -> Result<LogPage, PlatformError> {
        let parsed_source = parse_source(source.as_str())?;
        if !Path::new(LOG_EXECUTABLE).is_file() {
            return Err(PlatformError::unavailable(
                "macOS Unified Logging",
                "/usr/bin/log is unavailable",
            ));
        }
        let cursor_rank = after.and_then(cursor_rank);
        let reset = after.is_some() && cursor_rank.is_none();
        if reset {
            self.seen.clear();
            self.seen_order.clear();
        }
        let args = log_args(
            parsed_source,
            if after.is_some() {
                FOLLOW_WINDOW
            } else {
                INITIAL_WINDOW
            },
        );
        let output = run_bounded(
            Path::new(LOG_EXECUTABLE),
            &args,
            LOG_TIMEOUT,
            MAX_OUTPUT,
            "macOS Unified Logging",
            "log show",
        )?;
        let text = std::str::from_utf8(&output).map_err(|error| {
            PlatformError::invalid_data("parsing macOS Unified Logging", error.to_string())
        })?;
        let mut entries = parse_ndjson(text)?;
        if let Some(cursor) = cursor_rank {
            entries.retain(|entry| {
                let rank = record_rank(entry.record_id.as_deref());
                let id = entry.record_id.as_deref().unwrap_or("");
                !self.seen.contains(id) && rank.is_some_and(|rank| rank.0 >= cursor.0)
            });
        }
        entries.sort_by_key(|entry| record_rank(entry.record_id.as_deref()));
        entries.dedup_by(|a, b| a.record_id == b.record_id);
        for entry in &entries {
            if let Some(id) = &entry.record_id {
                self.remember(id);
            }
        }
        if entries.len() > max_lines.clamp(1, MAX_LINES) {
            entries.drain(..entries.len() - max_lines.clamp(1, MAX_LINES));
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

impl MacUnifiedLogProvider {
    fn remember(&mut self, record_id: &str) {
        if !self.seen.insert(record_id.to_owned()) {
            return;
        }
        self.seen_order.push_back(record_id.to_owned());
        while self.seen_order.len() > MAX_REMEMBERED_RECORDS {
            if let Some(expired) = self.seen_order.pop_front() {
                self.seen.remove(&expired);
            }
        }
    }
}

fn parse_source(value: &str) -> Result<MacLogSource, PlatformError> {
    match value {
        "macos:all" => Ok(MacLogSource::All),
        "macos:kernel" => Ok(MacLogSource::Kernel),
        _ => Err(PlatformError::invalid_data(
            "macOS Unified Logging",
            "unknown unified log source id",
        )),
    }
}

fn log_args(source: MacLogSource, window: &str) -> Vec<String> {
    let mut args = vec![
        "show",
        "--style",
        "ndjson",
        "--no-pager",
        "--color",
        "none",
        "--timezone",
        "UTC",
        "--info",
        "--last",
        window,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    if source == MacLogSource::Kernel {
        args.extend(["--process".to_owned(), "kernel".to_owned()]);
    }
    args
}

fn parse_ndjson(text: &str) -> Result<Vec<LogEntry>, PlatformError> {
    let mut entries = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let value = serde_json::from_str::<Value>(line).map_err(|error| {
            PlatformError::invalid_data("parsing macOS Unified Logging", error.to_string())
        })?;
        let object = value.as_object().ok_or_else(|| {
            PlatformError::invalid_data(
                "parsing macOS Unified Logging",
                "NDJSON record is not an object",
            )
        })?;
        if object.contains_key("finished") {
            continue;
        }
        let raw_timestamp = object
            .get("timestamp")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                PlatformError::invalid_data(
                    "parsing macOS Unified Logging",
                    "log record is missing timestamp",
                )
            })?;
        let (timestamp, micros) = parse_timestamp(raw_timestamp).ok_or_else(|| {
            PlatformError::invalid_data(
                "parsing macOS Unified Logging",
                format!("unsupported unified log timestamp: {raw_timestamp}"),
            )
        })?;
        let process_id = object
            .get("processID")
            .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()));
        let thread_id = object
            .get("threadID")
            .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()));
        let subsystem = object.get("subsystem").and_then(Value::as_str);
        let category = object.get("category").and_then(Value::as_str);
        let process = object
            .get("processImagePath")
            .and_then(Value::as_str)
            .and_then(|path| Path::new(path).file_name())
            .and_then(|name| name.to_str());
        let provider = match (
            subsystem.filter(|value| !value.is_empty()),
            category.filter(|value| !value.is_empty()),
        ) {
            (Some(subsystem), Some(category)) => Some(truncate_field(
                &format!("{subsystem}/{category}"),
                MAX_FIELD_CHARS,
            )),
            (Some(subsystem), None) => Some(truncate_field(subsystem, MAX_FIELD_CHARS)),
            (None, _) => process.map(|value| truncate_field(value, MAX_FIELD_CHARS)),
        };
        let message_type = object.get("messageType").and_then(Value::as_str);
        let raw_message = object
            .get("eventMessage")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let truncated = raw_message.chars().count() > MAX_MESSAGE_CHARS;
        let message = truncate_field(raw_message, MAX_MESSAGE_CHARS);
        let process_text = process_id
            .map(|value| value.to_string())
            .unwrap_or_default();
        let thread_text = thread_id.map(|value| value.to_string()).unwrap_or_default();
        let fingerprint = fingerprint(&[
            &process_text,
            &thread_text,
            object
                .get("subsystem")
                .and_then(Value::as_str)
                .unwrap_or(""),
            category.unwrap_or(""),
            &message,
        ]);
        let record_id = format!("{micros}:{fingerprint:016x}");
        entries.push(LogEntry {
            timestamp: Some(timestamp),
            level: map_message_type(message_type),
            provider,
            event_id: None,
            record_id: Some(record_id),
            message,
            truncated,
        });
    }
    Ok(entries)
}

fn map_message_type(value: Option<&str>) -> LogLevel {
    match value.map(str::to_ascii_lowercase).as_deref() {
        Some("fault") => LogLevel::Critical,
        Some("error") => LogLevel::Error,
        Some("debug") => LogLevel::Verbose,
        Some("default" | "info" | "notice") => LogLevel::Information,
        _ => LogLevel::Unknown,
    }
}

fn truncate_field(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    value.chars().take(max_chars).collect()
}

fn fingerprint(parts: &[&str]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for part in parts {
        for byte in part.as_bytes().iter().chain(std::iter::once(&0xff)) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn cursor_rank(cursor: &LogCursor) -> Option<(u64, u64)> {
    record_rank(Some(cursor.as_str()))
}

fn record_rank(record_id: Option<&str>) -> Option<(u64, u64)> {
    let (micros, fingerprint) = record_id?.split_once(':')?;
    Some((
        micros.parse().ok()?,
        u64::from_str_radix(fingerprint, 16).ok()?,
    ))
}

fn parse_timestamp(value: &str) -> Option<(SystemTime, u64)> {
    let bytes = value.as_bytes();
    if bytes.len() < 19
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !matches!(bytes.get(10), Some(b'T' | b' '))
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let year = value.get(0..4)?.parse::<i64>().ok()?;
    let month = value.get(5..7)?.parse::<u32>().ok()?;
    let day = value.get(8..10)?.parse::<u32>().ok()?;
    let hour = value.get(11..13)?.parse::<u32>().ok()?;
    let minute = value.get(14..16)?.parse::<u32>().ok()?;
    let second = value.get(17..19)?.parse::<u32>().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let mut index = 19usize;
    let mut nanos = 0u32;
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        if index == start || index - start > 9 {
            return None;
        }
        for byte in &bytes[start..index] {
            nanos = nanos * 10 + u32::from(byte - b'0');
        }
        for _ in index - start..9 {
            nanos *= 10;
        }
    }
    let offset = match bytes.get(index) {
        Some(b'Z') if index + 1 == bytes.len() => 0i64,
        Some(sign @ (b'+' | b'-')) => {
            let digits = &value[index + 1..];
            let (hours, minutes) = match digits.len() {
                4 => (
                    digits.get(0..2)?.parse::<i64>().ok()?,
                    digits.get(2..4)?.parse::<i64>().ok()?,
                ),
                5 if digits.as_bytes()[2] == b':' => (
                    digits.get(0..2)?.parse::<i64>().ok()?,
                    digits.get(3..5)?.parse::<i64>().ok()?,
                ),
                _ => return None,
            };
            if hours > 23 || minutes > 59 {
                return None;
            }
            let magnitude = hours * 3600 + minutes * 60;
            if *sign == b'+' { magnitude } else { -magnitude }
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, day);
    let seconds =
        days * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second)
            - offset;
    if seconds < 0 {
        return None;
    }
    let seconds = seconds as u64;
    let micros = seconds.checked_mul(1_000_000)? + u64::from(nanos / 1_000);
    let time = UNIX_EPOCH.checked_add(Duration::new(seconds, nanos))?;
    Some((time, micros))
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let day = i64::from(day);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{"timestamp":"2026-12-25 10:30:00.123456+0000","processID":42,"threadID":7,"processImagePath":"/usr/libexec/demo","subsystem":"com.example.demo","category":"network","messageType":"Error","eventMessage":"connection failed"}
{"timestamp":"2026-12-25 10:30:01.000000+0000","processID":1,"threadID":1,"processImagePath":"/kernel","subsystem":"","category":"","messageType":"Default","eventMessage":"kernel notice"}
{"count":2,"finished":1}
"#;

    #[test]
    fn ndjson_maps_messages_levels_providers_and_finishes() {
        let entries = parse_ndjson(FIXTURE).expect("unified log fixture");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(
            entries[0].provider.as_deref(),
            Some("com.example.demo/network")
        );
        assert_eq!(entries[0].message, "connection failed");
        assert!(!entries[0].truncated);
        assert_eq!(entries[1].level, LogLevel::Information);
        assert!(
            entries
                .iter()
                .all(|entry| record_rank(entry.record_id.as_deref()).is_some())
        );
    }

    #[test]
    fn timestamp_parser_applies_offsets_and_microseconds() {
        let (utc, micros) = parse_timestamp("1970-01-01 00:00:00.000001+0000").expect("epoch");
        assert_eq!(utc, UNIX_EPOCH + Duration::from_micros(1));
        assert_eq!(micros, 1);
        let (shifted, _) = parse_timestamp("1970-01-01 02:00:01+02:00").expect("offset");
        assert_eq!(shifted, UNIX_EPOCH + Duration::from_secs(1));
        assert!(parse_timestamp("not-a-time").is_none());
    }

    #[test]
    fn args_use_bounded_ndjson_and_documented_kernel_process_option() {
        let args = log_args(MacLogSource::Kernel, FOLLOW_WINDOW);
        assert!(args.contains(&"--style".to_owned()));
        assert!(args.contains(&"ndjson".to_owned()));
        assert!(args.contains(&"--last".to_owned()));
        assert!(args.contains(&"10s".to_owned()));
        assert!(args.windows(2).any(|pair| pair == ["--process", "kernel"]));
    }

    #[test]
    fn cursor_filter_keeps_only_newer_ranked_records() {
        let cursor = LogCursor::new("1000:000000000000000a");
        let old = cursor_rank(&cursor).unwrap();
        assert!(record_rank(Some("1000:000000000000000b")) > Some(old));
        assert!(record_rank(Some("1001:0000000000000000")) > Some(old));
        assert!(record_rank(Some("1000:000000000000000a")) <= Some(old));
    }
}
