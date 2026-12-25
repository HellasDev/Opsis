use std::time::{Duration, SystemTime, UNIX_EPOCH};

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS,
};
use windows_sys::Win32::System::EventLog::{
    EVT_HANDLE, EvtClose, EvtNext, EvtNextChannelPath, EvtOpenChannelEnum, EvtQuery,
    EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender, EvtRenderEventXml,
};

use crate::core::{
    ErrorKind, LogCapabilities, LogCursor, LogEntry, LogLevel, LogPage, LogSource, LogSourceId,
    PlatformError, Support,
};

use super::super::traits::LogProvider;

const MAX_CHANNELS: usize = 512;
const MAX_LINES: usize = 500;
const MAX_EVENT_XML_BYTES: usize = 256 * 1024;
const MAX_MESSAGE_CHARS: usize = 4096;
const MAX_DATA_FIELDS: usize = 16;
const MAX_DATA_CHARS: usize = 512;

pub(super) struct WindowsEventLogProvider;

impl WindowsEventLogProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

struct EvtHandle(EVT_HANDLE);

impl Drop for EvtHandle {
    fn drop(&mut self) {
        // SAFETY: Every wrapped handle was returned by a successful Event Log
        // API call and is closed exactly once.
        unsafe {
            EvtClose(self.0);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedEvent {
    record_id: u64,
    timestamp: Option<SystemTime>,
    level: LogLevel,
    provider: Option<String>,
    event_id: u32,
    message: String,
    truncated: bool,
}

impl LogProvider for WindowsEventLogProvider {
    fn capabilities(&self) -> LogCapabilities {
        LogCapabilities {
            read: Support::Supported,
            follow: Support::Supported,
        }
    }

    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError> {
        // SAFETY: A null session selects the local Event Log service.
        let enumeration = unsafe { EvtOpenChannelEnum(0, 0) };
        if enumeration == 0 {
            return Err(last_evt_error("listing Windows Event Log channels"));
        }
        let _enumeration = EvtHandle(enumeration);
        let mut sources = Vec::new();
        while sources.len() < MAX_CHANNELS {
            let channel = next_channel_path(enumeration)?;
            let Some(channel) = channel else {
                break;
            };
            if channel.is_empty() {
                continue;
            }
            sources.push(LogSource {
                id: LogSourceId::new(channel.clone()),
                label: channel,
            });
        }
        sources.sort_by_key(|source| (channel_rank(&source.label), source.label.to_lowercase()));
        Ok(sources)
    }

    fn read(
        &mut self,
        source: &LogSourceId,
        after: Option<&LogCursor>,
        max_lines: usize,
    ) -> Result<LogPage, PlatformError> {
        if source.as_str().contains('\0') {
            return Err(PlatformError::invalid_data(
                "reading Windows Event Log",
                "channel name contains an embedded NUL",
            ));
        }
        let limit = max_lines.clamp(1, MAX_LINES);
        let channel = null_terminated_wide(source.as_str());
        let query = null_terminated_wide("*");
        // Reverse order lets follow mode inspect only new records after its
        // cursor without paging backwards through the whole channel.
        let flags = EvtQueryChannelPath | EvtQueryReverseDirection;
        // SAFETY: Both strings are valid for the duration of the call.
        let result = unsafe { EvtQuery(0, channel.as_ptr(), query.as_ptr(), flags) };
        if result == 0 {
            return Err(last_evt_error("querying Windows Event Log"));
        }
        let _result = EvtHandle(result);

        let mut invalid_cursor = false;
        let requested_cursor = match after {
            Some(cursor) => match cursor.as_str().parse::<u64>() {
                Ok(value) => Some(value),
                Err(_) => {
                    invalid_cursor = true;
                    None
                }
            },
            None => None,
        };
        let mut newest_record = None;
        let mut collected: Vec<ParsedEvent> = Vec::with_capacity(limit);

        while let Some(event) = next_event(result)? {
            let event = EvtHandle(event);
            let xml = render_event_xml(event.0)?;
            let parsed = parse_event_xml(&xml)?;
            let first_event = newest_record.is_none();
            newest_record.get_or_insert(parsed.record_id);

            if let Some(cursor) = requested_cursor {
                if first_event && cursor > parsed.record_id {
                    invalid_cursor = true;
                }
                if !invalid_cursor && parsed.record_id <= cursor {
                    break;
                }
            }
            collected.push(parsed);
            if collected.len() >= limit {
                break;
            }
        }

        if let (Some(cursor), Some(newest)) = (requested_cursor, newest_record)
            && cursor > newest
        {
            // The channel was cleared and its record IDs restarted. Treat the
            // returned tail as a deliberate reset rather than an endless gap.
            invalid_cursor = true;
        }
        if requested_cursor.is_some() && newest_record.is_none() {
            invalid_cursor = true;
        }

        collected.reverse();
        let next_cursor = collected
            .last()
            .map(|event| LogCursor::new(event.record_id.to_string()))
            .or_else(|| after.cloned().filter(|_| !invalid_cursor));
        let entries = collected
            .into_iter()
            .map(|event| LogEntry {
                timestamp: event.timestamp,
                level: event.level,
                provider: event.provider,
                event_id: Some(event.event_id.to_string()),
                record_id: Some(event.record_id.to_string()),
                message: event.message,
                truncated: event.truncated,
            })
            .collect();

        Ok(LogPage {
            source: source.clone(),
            entries,
            captured_at: SystemTime::now(),
            next_cursor,
            reset: invalid_cursor,
        })
    }
}

fn channel_rank(label: &str) -> u8 {
    match label {
        "System" => 0,
        "Application" => 1,
        "Security" => 2,
        "Setup" => 3,
        "ForwardedEvents" => 4,
        _ => 5,
    }
}

fn next_channel_path(enumeration: EVT_HANDLE) -> Result<Option<String>, PlatformError> {
    let mut buffer = vec![0u16; 256];
    loop {
        let mut used = 0u32;
        // SAFETY: buffer points to writable UTF-16 storage of buffer.len().
        let ok = unsafe {
            EvtNextChannelPath(
                enumeration,
                buffer.len() as u32,
                buffer.as_mut_ptr(),
                &mut used,
            )
        };
        if ok != 0 {
            let length = (used as usize).min(buffer.len());
            let path = &buffer[..length];
            let path = path.strip_suffix(&[0]).unwrap_or(path);
            return Ok(Some(String::from_utf16_lossy(path)));
        }
        let error = std::io::Error::last_os_error();
        match error.raw_os_error().map(|code| code as u32) {
            Some(ERROR_NO_MORE_ITEMS) => return Ok(None),
            Some(ERROR_INSUFFICIENT_BUFFER) if used as usize > buffer.len() => {
                buffer.resize(used as usize, 0);
            }
            _ => return Err(map_evt_error("listing Windows Event Log channels", error)),
        }
    }
}

fn next_event(result: EVT_HANDLE) -> Result<Option<EVT_HANDLE>, PlatformError> {
    let mut event = 0;
    let mut returned = 0u32;
    // SAFETY: result is a live query result set and event/returned are writable.
    let ok = unsafe { EvtNext(result, 1, &mut event, 0, 0, &mut returned) };
    if ok != 0 && returned == 1 {
        return Ok(Some(event));
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error().map(|code| code as u32) == Some(ERROR_NO_MORE_ITEMS) {
        Ok(None)
    } else {
        Err(map_evt_error("reading Windows Event Log events", error))
    }
}

fn render_event_xml(event: EVT_HANDLE) -> Result<String, PlatformError> {
    let mut used = 0u32;
    let mut property_count = 0u32;
    // SAFETY: A zero-sized query is the documented way to obtain the required
    // buffer length; all output pointers are valid.
    let first = unsafe {
        EvtRender(
            0,
            event,
            EvtRenderEventXml,
            0,
            std::ptr::null_mut(),
            &mut used,
            &mut property_count,
        )
    };
    if first == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error().map(|code| code as u32) != Some(ERROR_INSUFFICIENT_BUFFER) {
            return Err(map_evt_error("rendering Windows Event Log event", error));
        }
    }
    if used == 0 || used as usize > MAX_EVENT_XML_BYTES {
        return Err(PlatformError::invalid_data(
            "rendering Windows Event Log event",
            format!("event XML exceeds the {MAX_EVENT_XML_BYTES}-byte safety limit"),
        ));
    }

    let mut buffer = vec![0u16; (used as usize).div_ceil(2)];
    let byte_len = buffer.len() * std::mem::size_of::<u16>();
    let mut rendered = 0u32;
    // SAFETY: buffer is writable for byte_len bytes and event is a live handle.
    let ok = unsafe {
        EvtRender(
            0,
            event,
            EvtRenderEventXml,
            byte_len as u32,
            buffer.as_mut_ptr().cast(),
            &mut rendered,
            &mut property_count,
        )
    };
    if ok == 0 {
        return Err(last_evt_error("rendering Windows Event Log event"));
    }
    let length = (rendered as usize / 2).min(buffer.len());
    let slice = &buffer[..length];
    let slice = slice.strip_suffix(&[0]).unwrap_or(slice);
    String::from_utf16(slice).map_err(|_| {
        PlatformError::invalid_data(
            "rendering Windows Event Log event",
            "Event Log API returned invalid UTF-16 XML",
        )
    })
}

fn parse_event_xml(xml: &str) -> Result<ParsedEvent, PlatformError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let mut provider = String::new();
    let mut event_id = String::new();
    let mut level = String::new();
    let mut record_id = String::new();
    let mut timestamp = None;
    let mut data = Vec::new();

    loop {
        let event = reader.read_event().map_err(|error| {
            PlatformError::invalid_data("parsing Windows Event Log XML", error.to_string())
        })?;
        match event {
            Event::Start(element) => {
                inspect_start(&element, &mut provider, &mut timestamp)?;
                stack.push(local_name(&element));
                texts.push(String::new());
            }
            Event::Empty(element) => {
                inspect_start(&element, &mut provider, &mut timestamp)?;
            }
            Event::Text(text) => {
                let Some(current) = texts.last_mut() else {
                    continue;
                };
                if current.chars().count() >= MAX_DATA_CHARS {
                    continue;
                }
                let decoded = text.xml_content(XmlVersion::Implicit1_0);
                let value = quick_xml::escape::unescape(&decoded).map_err(|error| {
                    PlatformError::invalid_data("parsing Windows Event Log XML", error.to_string())
                })?;
                append_capped(current, &value);
            }
            Event::GeneralRef(reference) => {
                let Some(current) = texts.last_mut() else {
                    continue;
                };
                let encoded = format!("&{};", reference.as_ref());
                let value = quick_xml::escape::unescape(&encoded).map_err(|error| {
                    PlatformError::invalid_data("parsing Windows Event Log XML", error.to_string())
                })?;
                append_capped(current, &value);
            }
            Event::End(_) => {
                let Some(name) = stack.pop() else {
                    continue;
                };
                let value = texts.pop().unwrap_or_default();
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if name == "EventID" && stack.iter().any(|part| part == "System") {
                    event_id = trimmed.to_owned();
                } else if name == "Level" && stack.iter().any(|part| part == "System") {
                    level = trimmed.to_owned();
                } else if name == "EventRecordID" && stack.iter().any(|part| part == "System") {
                    record_id = trimmed.to_owned();
                } else if data.len() < MAX_DATA_FIELDS
                    && ((name == "Data" && stack.iter().any(|part| part == "EventData"))
                        || stack.iter().any(|part| part == "UserData"))
                {
                    data.push(trimmed.chars().take(MAX_DATA_CHARS).collect::<String>());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    let record_id = record_id.parse::<u64>().map_err(|_| {
        PlatformError::invalid_data(
            "parsing Windows Event Log XML",
            "event is missing a valid EventRecordID",
        )
    })?;
    let id = event_id.parse::<u32>().map_err(|_| {
        PlatformError::invalid_data(
            "parsing Windows Event Log XML",
            "event is missing a valid EventID",
        )
    })?;
    let level = match level.as_str() {
        "1" => LogLevel::Critical,
        "2" => LogLevel::Error,
        "3" => LogLevel::Warning,
        "4" | "0" => LogLevel::Information,
        "5" => LogLevel::Verbose,
        _ => LogLevel::Unknown,
    };
    let provider = (!provider.is_empty()).then_some(provider);
    let mut message = data.join(" | ");
    let truncated = message.chars().count() > MAX_MESSAGE_CHARS;
    truncate_chars(&mut message, MAX_MESSAGE_CHARS);

    Ok(ParsedEvent {
        record_id,
        timestamp,
        level,
        provider,
        event_id: id,
        message,
        truncated,
    })
}

fn inspect_start(
    element: &BytesStart<'_>,
    provider: &mut String,
    timestamp: &mut Option<SystemTime>,
) -> Result<(), PlatformError> {
    let name = local_name(element);
    if name != "Provider" && name != "TimeCreated" {
        return Ok(());
    }
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| {
            PlatformError::invalid_data("parsing Windows Event Log XML", error.to_string())
        })?;
        let key = attribute.key.local_name().as_ref().to_owned();
        if (name == "Provider" && key == "Name") || (name == "TimeCreated" && key == "SystemTime") {
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|error| {
                    PlatformError::invalid_data("parsing Windows Event Log XML", error.to_string())
                })?;
            if name == "Provider" {
                provider.clear();
                provider.extend(value.chars().take(MAX_DATA_CHARS));
            } else if timestamp.is_none() {
                *timestamp = parse_rfc3339_utc(&value);
            }
        }
    }
    Ok(())
}

fn local_name(element: &BytesStart<'_>) -> String {
    element.local_name().as_ref().to_owned()
}

fn truncate_chars(value: &mut String, max: usize) {
    if value.chars().count() > max
        && let Some((index, _)) = value.char_indices().nth(max)
    {
        value.truncate(index);
    }
}

fn append_capped(target: &mut String, value: &str) {
    let remaining = MAX_DATA_CHARS.saturating_sub(target.chars().count());
    target.extend(value.chars().take(remaining));
}

fn parse_rfc3339_utc(value: &str) -> Option<SystemTime> {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || !matches!(bytes.get(10), Some(b'T' | b't' | b' '))
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.last() != Some(&b'Z')
    {
        return None;
    }
    let year = value.get(0..4)?.parse::<i64>().ok()?;
    let month = value.get(5..7)?.parse::<u32>().ok()?;
    let day = value.get(8..10)?.parse::<u32>().ok()?;
    let hour = value.get(11..13)?.parse::<u32>().ok()?;
    let minute = value.get(14..16)?.parse::<u32>().ok()?;
    let second = value.get(17..19)?.parse::<u32>().ok()?;
    let fraction = if bytes.len() > 20 {
        let fraction = value.get(20..bytes.len() - 1)?;
        if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let mut nanos = 0u32;
        for byte in fraction.bytes().take(9) {
            nanos = nanos * 10 + u32::from(byte - b'0');
        }
        for _ in fraction.len().min(9)..9 {
            nanos *= 10;
        }
        nanos
    } else {
        0
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    let seconds = days as u64 * 86_400
        + u64::from(hour) * 3_600
        + u64::from(minute) * 60
        + u64::from(second.min(59));
    Some(UNIX_EPOCH + Duration::new(seconds, fraction))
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

fn null_terminated_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_evt_error(operation: &'static str) -> PlatformError {
    map_evt_error(operation, std::io::Error::last_os_error())
}

fn map_evt_error(operation: &'static str, error: std::io::Error) -> PlatformError {
    match error.raw_os_error().map(|code| code as u32) {
        Some(ERROR_ACCESS_DENIED) => PlatformError::permission_denied(
            operation,
            "this account cannot read the channel; Opsis will not elevate or request credentials",
        ),
        Some(2 | 15007) => PlatformError::new(
            ErrorKind::NotFound,
            operation,
            "Windows Event Log channel was not found",
        ),
        _ => PlatformError::unavailable(operation, error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_xml_maps_to_one_capped_display_message() {
        let xml = r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event"><System><Provider Name="Service Control Manager"/><EventID Qualifiers="16384">7036</EventID><Level>4</Level><TimeCreated SystemTime="2026-12-24T14:15:16.1234567Z"/><EventRecordID>812</EventRecordID><Channel>System</Channel></System><EventData><Data Name="param1">Windows Update</Data><Data Name="param2">running</Data></EventData></Event>"#;
        let event = parse_event_xml(xml).expect("representative event XML");
        assert_eq!(event.record_id, 812);
        assert_eq!(event.level, LogLevel::Information);
        assert_eq!(event.provider.as_deref(), Some("Service Control Manager"));
        assert_eq!(event.event_id, 7036);
        assert_eq!(event.message, "Windows Update | running");
        assert_eq!(
            event.timestamp.expect("timestamp"),
            UNIX_EPOCH + Duration::new(1_798_121_716, 123_456_700)
        );
    }

    #[test]
    fn user_data_and_entities_are_preserved_as_plain_text() {
        let xml = r#"<Event><System><Provider Name="Contoso &amp; Co"/><EventID>42</EventID><Level>2</Level><TimeCreated SystemTime="2026-01-02T03:04:05Z"/><EventRecordID>17</EventRecordID></System><UserData><Job><Name>A &lt; B</Name><State>failed</State></Job></UserData></Event>"#;
        let event = parse_event_xml(xml).expect("user data event");
        assert_eq!(event.record_id, 17);
        assert_eq!(event.level, LogLevel::Error);
        assert_eq!(event.provider.as_deref(), Some("Contoso & Co"));
        assert_eq!(event.event_id, 42);
        assert_eq!(event.message, "A < B | failed");
    }

    #[test]
    fn malformed_or_incomplete_event_is_rejected() {
        assert!(parse_event_xml("<Event><System>").is_err());
        assert!(parse_event_xml("<Event><System><EventID>1</EventID></System></Event>").is_err());
    }

    #[test]
    fn rfc3339_parser_accepts_fractional_seconds_and_rejects_bad_values() {
        assert_eq!(parse_rfc3339_utc("1970-01-01T00:00:00Z"), Some(UNIX_EPOCH));
        assert_eq!(
            parse_rfc3339_utc("2026-12-24T14:15:16Z"),
            Some(UNIX_EPOCH + Duration::from_secs(1_798_121_716))
        );
        assert_eq!(parse_rfc3339_utc("2026-13-24T14:15:16Z"), None);
        assert_eq!(parse_rfc3339_utc("2026-12-24 14:15:16 UTC"), None);
    }
}
