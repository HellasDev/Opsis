use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::core::{
    ErrorKind, LogSourceId, PlatformError, ServiceAction, ServiceCapabilities,
    ServiceControlCapabilities, ServiceControlOutcome, ServiceId, ServiceInfo, ServiceScope,
    ServiceState, Snapshot, Support,
};

use super::super::command::run_bounded;
use super::super::traits::{ServiceControlProvider, ServiceProvider};

const MAX_OUTPUT: usize = 4 * 1024 * 1024;
const SYSTEMCTL_TIMEOUT: Duration = Duration::from_secs(5);
const SYSTEMCTL_CANDIDATES: [&str; 4] = [
    "/usr/bin/systemctl",
    "/bin/systemctl",
    "/usr/local/bin/systemctl",
    "/run/current-system/sw/bin/systemctl",
];

pub(super) struct LinuxServiceProvider;
pub(super) struct LinuxServiceControlProvider;

impl LinuxServiceProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

impl LinuxServiceControlProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedService {
    unit: String,
    load: String,
    active: String,
    sub: String,
    description: String,
}

impl ServiceProvider for LinuxServiceProvider {
    fn capabilities(&self) -> ServiceCapabilities {
        ServiceCapabilities {
            list: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError> {
        let systemctl = systemctl_path()?;
        let system = enumerate_manager(&systemctl, ServiceScope::System);
        let user = enumerate_manager(&systemctl, ServiceScope::User);
        let (mut items, skipped_items) = match (system, user) {
            (Ok(mut system), Ok(user)) => {
                system.extend(user);
                (system, 0)
            }
            (Ok(system), Err(_)) => (system, 1),
            (Err(_), Ok(user)) => (user, 1),
            (Err(system_error), Err(user_error)) => {
                return Err(PlatformError::unavailable(
                    "Linux services",
                    format!(
                        "neither system nor user manager was readable: {system_error}; {user_error}"
                    ),
                ));
            }
        };
        items.sort_by(|a, b| {
            a.id.scope.cmp(&b.id.scope).then_with(|| {
                a.id.native_name
                    .to_ascii_lowercase()
                    .cmp(&b.id.native_name.to_ascii_lowercase())
            })
        });
        Ok(Snapshot::new(items, SystemTime::now(), skipped_items))
    }
}

impl ServiceControlProvider for LinuxServiceControlProvider {
    fn capabilities(&self) -> ServiceControlCapabilities {
        ServiceControlCapabilities {
            start: Support::Supported,
            stop: Support::Supported,
            restart: Support::Supported,
        }
    }

    fn control(
        &mut self,
        target: &ServiceId,
        action: ServiceAction,
    ) -> Result<ServiceControlOutcome, PlatformError> {
        if !valid_unit_name(&target.native_name) {
            return Err(PlatformError::invalid_data(
                "service control",
                "refusing a service target that is not a safe native unit name",
            ));
        }
        let systemctl = systemctl_path()?;
        let verb = match action {
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
        };
        let mut args = Vec::new();
        if target.scope == ServiceScope::User {
            args.push("--user".to_owned());
        }
        args.extend(
            [
                "--no-ask-password",
                "--no-block",
                "--no-pager",
                verb,
                target.native_name.as_str(),
            ]
            .into_iter()
            .map(str::to_owned),
        );
        match run_bounded(
            &systemctl,
            &args,
            SYSTEMCTL_TIMEOUT,
            MAX_OUTPUT,
            "service control",
            "systemctl",
        ) {
            Ok(_) => Ok(ServiceControlOutcome::Requested),
            Err(error)
                if error.kind != ErrorKind::PermissionDenied
                    && (error.message.contains("could not be found")
                        || error.message.contains("not loaded")
                        || error.message.contains("not found")) =>
            {
                Err(PlatformError::new(
                    ErrorKind::NotFound,
                    "service control",
                    "the selected systemd service no longer exists",
                ))
            }
            Err(error) => Err(error),
        }
    }
}

fn enumerate_manager(
    systemctl: &std::path::Path,
    scope: ServiceScope,
) -> Result<Vec<ServiceInfo>, PlatformError> {
    let mut args = Vec::new();
    if scope == ServiceScope::User {
        args.push("--user".to_owned());
    }
    args.extend(
        [
            "--no-pager",
            "--no-legend",
            "--plain",
            "--all",
            "--type=service",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    let output = run_bounded(
        systemctl,
        &args,
        SYSTEMCTL_TIMEOUT,
        MAX_OUTPUT,
        "Linux services",
        "systemctl",
    )?;
    let text = std::str::from_utf8(&output).map_err(|error| {
        PlatformError::invalid_data("parsing Linux services", error.to_string())
    })?;
    Ok(parse_services(text)
        .into_iter()
        .map(|service| map_service(scope, service))
        .collect())
}

fn map_service(scope: ServiceScope, service: ParsedService) -> ServiceInfo {
    ServiceInfo {
        id: ServiceId {
            scope,
            native_name: service.unit.clone(),
        },
        display_name: service.unit.clone(),
        description: (!service.description.is_empty()).then_some(service.description),
        state: map_state(&service.active),
        state_detail: Some(format!(
            "{} · {} · {}",
            service.load, service.sub, service.active
        )),
        log_source: valid_unit_name(&service.unit).then(|| {
            let prefix = if scope == ServiceScope::System {
                "journal:unit:"
            } else {
                "journal:user-unit:"
            };
            LogSourceId::new(format!("{prefix}{}", service.unit))
        }),
    }
}

fn systemctl_path() -> Result<PathBuf, PlatformError> {
    SYSTEMCTL_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
        .ok_or_else(|| {
            PlatformError::unavailable(
                "Linux services",
                "systemctl was not found in the trusted system binary paths",
            )
        })
}

fn parse_services(text: &str) -> Vec<ParsedService> {
    text.lines()
        .filter_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 4 {
                return None;
            }
            let mut unit = fields[0];
            if matches!(unit, "●" | "○" | "×" | "↻") {
                unit = *fields.get(1)?;
            }
            if !valid_unit_name(unit) || !unit.ends_with(".service") {
                return None;
            }
            let offset = usize::from(fields[0] != unit);
            let load = fields.get(1 + offset)?.to_string();
            let active = fields.get(2 + offset)?.to_string();
            let sub = fields.get(3 + offset)?.to_string();
            let description = line
                .split_whitespace()
                .skip(4 + offset)
                .collect::<Vec<_>>()
                .join(" ");
            Some(ParsedService {
                unit: unit.to_owned(),
                load,
                active,
                sub,
                description,
            })
        })
        .collect()
}

fn map_state(active: &str) -> ServiceState {
    match active {
        "active" | "reloading" | "refreshing" => ServiceState::Active,
        "inactive" | "maintenance" => ServiceState::Inactive,
        "failed" => ServiceState::Failed,
        "activating" => ServiceState::Activating,
        "deactivating" => ServiceState::Deactivating,
        _ => ServiceState::Unknown,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemctl_list_records_map_native_states_and_descriptions() {
        let fixture = "nginx.service loaded active running A high performance web server\n\
broken.service loaded failed failed Failed service with spaces\n\
idle.service loaded inactive dead Idle service\n\
boot.service loaded activating start-pre Booting service\n";
        let rows = parse_services(fixture);
        assert_eq!(rows.len(), 4);
        assert_eq!(map_state(&rows[0].active), ServiceState::Active);
        assert_eq!(rows[0].description, "A high performance web server");
        assert_eq!(map_state(&rows[1].active), ServiceState::Failed);
        assert_eq!(map_state(&rows[2].active), ServiceState::Inactive);
        assert_eq!(map_state(&rows[3].active), ServiceState::Activating);
    }

    #[test]
    fn service_targets_reject_options_and_non_service_names() {
        assert!(valid_unit_name("demo-api.service"));
        assert!(valid_unit_name("demo@blue.service"));
        assert!(!valid_unit_name("--help"));
        assert!(!valid_unit_name("../demo.service"));
        assert!(!valid_unit_name("demo service"));
    }

    #[test]
    fn service_log_links_preserve_the_manager_scope() {
        let parsed = ParsedService {
            unit: "demo.service".to_owned(),
            load: "loaded".to_owned(),
            active: "active".to_owned(),
            sub: "running".to_owned(),
            description: "Demo".to_owned(),
        };
        let system = map_service(ServiceScope::System, parsed.clone());
        let user = map_service(ServiceScope::User, parsed);
        assert_eq!(
            system.log_source.as_ref().map(LogSourceId::as_str),
            Some("journal:unit:demo.service")
        );
        assert_eq!(
            user.log_source.as_ref().map(LogSourceId::as_str),
            Some("journal:user-unit:demo.service")
        );
    }
}
