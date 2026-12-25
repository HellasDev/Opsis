use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::core::{
    ErrorKind, PlatformError, ServiceAction, ServiceCapabilities, ServiceControlCapabilities,
    ServiceControlOutcome, ServiceId, ServiceInfo, ServiceScope, ServiceState, Snapshot, Support,
};

use super::super::command::run_bounded;
use super::super::traits::{ServiceControlProvider, ServiceProvider};

const LAUNCHCTL: &str = "/bin/launchctl";
const MAX_OUTPUT: usize = 4 * 1024 * 1024;
const LAUNCHCTL_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct MacLaunchdServiceProvider;
pub(super) struct MacLaunchdServiceControlProvider;

impl MacLaunchdServiceProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

impl MacLaunchdServiceControlProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LaunchdJob {
    label: String,
    pid: Option<u32>,
    last_exit: Option<i32>,
}

impl ServiceProvider for MacLaunchdServiceProvider {
    fn capabilities(&self) -> ServiceCapabilities {
        ServiceCapabilities {
            list: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError> {
        let executable = launchctl_path()?;
        let scope = active_scope();
        let args = vec!["list".to_owned()];
        let output = run_bounded(
            &executable,
            &args,
            LAUNCHCTL_TIMEOUT,
            MAX_OUTPUT,
            "macOS launchd services",
            "launchctl",
        )?;
        let text = std::str::from_utf8(&output).map_err(|error| {
            PlatformError::invalid_data("parsing macOS launchd services", error.to_string())
        })?;
        let mut items = parse_launchctl(text)
            .into_iter()
            .map(|job| {
                let (state, detail) = match job.pid {
                    Some(pid) => (ServiceState::Active, format!("running · PID {pid}")),
                    None => (
                        ServiceState::Inactive,
                        job.last_exit
                            .map(|code| format!("not running · last exit {code}"))
                            .unwrap_or_else(|| "not running".to_owned()),
                    ),
                };
                ServiceInfo {
                    id: ServiceId {
                        scope,
                        native_name: job.label.clone(),
                    },
                    display_name: job.label,
                    description: None,
                    state,
                    state_detail: Some(detail),
                    log_source: None,
                }
            })
            .collect::<Vec<_>>();
        items.sort_by(|a, b| {
            a.id.native_name
                .to_ascii_lowercase()
                .cmp(&b.id.native_name.to_ascii_lowercase())
        });
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

impl ServiceControlProvider for MacLaunchdServiceControlProvider {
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
        if target.scope != active_scope() {
            return Err(PlatformError::unavailable(
                "service control",
                "the launchd adapter controls only the active privilege domain",
            ));
        }
        if !valid_label(&target.native_name) {
            return Err(PlatformError::invalid_data(
                "service control",
                "refusing a launchd label with unsupported characters",
            ));
        }
        let executable = launchctl_path()?;
        let args = match action {
            ServiceAction::Start => vec!["start".to_owned(), target.native_name.clone()],
            ServiceAction::Stop => vec!["stop".to_owned(), target.native_name.clone()],
            ServiceAction::Restart => {
                let domain = if target.scope == ServiceScope::System {
                    "system".to_owned()
                } else {
                    // SAFETY: getuid has no preconditions and returns this process's UID.
                    format!("gui/{}", unsafe { libc::getuid() })
                };
                vec![
                    "kickstart".to_owned(),
                    "-k".to_owned(),
                    format!("{domain}/{}", target.native_name),
                ]
            }
        };
        match run_bounded(
            &executable,
            &args,
            LAUNCHCTL_TIMEOUT,
            MAX_OUTPUT,
            "service control",
            "launchctl",
        ) {
            Ok(_) => Ok(ServiceControlOutcome::Requested),
            Err(error)
                if error.kind != ErrorKind::PermissionDenied
                    && (error.message.contains("Could not find service")
                        || error.message.contains("No such process")) =>
            {
                Err(PlatformError::new(
                    ErrorKind::NotFound,
                    "service control",
                    "the selected launchd job no longer exists in this domain",
                ))
            }
            Err(error) => Err(error),
        }
    }
}

fn active_scope() -> ServiceScope {
    // SAFETY: geteuid has no preconditions and reports current effective UID.
    if unsafe { libc::geteuid() } == 0 {
        ServiceScope::System
    } else {
        ServiceScope::User
    }
}

fn launchctl_path() -> Result<PathBuf, PlatformError> {
    let path = PathBuf::from(LAUNCHCTL);
    if path.is_file() {
        Ok(path)
    } else {
        Err(PlatformError::unavailable(
            "macOS launchd services",
            "/bin/launchctl is unavailable",
        ))
    }
}

fn parse_launchctl(text: &str) -> Vec<LaunchdJob> {
    text.lines()
        .skip_while(|line| line.trim_start().starts_with("PID"))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?;
            let status = fields.next()?;
            let label = fields.next()?;
            if !valid_label(label) {
                return None;
            }
            Some(LaunchdJob {
                label: label.to_owned(),
                pid: (pid != "-").then(|| pid.parse::<u32>().ok()).flatten(),
                last_exit: status.parse::<i32>().ok(),
            })
        })
        .collect()
}

fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && label.len() <= 512
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn launchctl_list_maps_running_and_historical_exit_codes_honestly() {
        let fixture = "PID\tStatus\tLabel\n4242\t0\tcom.example.agent\n-\t78\tcom.example.legacy\n-\t0\tcom.example.idle\n";
        let jobs = parse_launchctl(fixture);
        assert_eq!(jobs.len(), 3);
        assert_eq!(jobs[0].pid, Some(4242));
        assert_eq!(jobs[1].last_exit, Some(78));
        assert_eq!(jobs[1].pid, None);
    }

    #[test]
    fn launchd_labels_reject_options_and_paths() {
        assert!(valid_label("com.example.agent"));
        assert!(!valid_label("--help"));
        assert!(!valid_label("../agent"));
        assert!(Path::new(LAUNCHCTL).is_absolute());
    }
}
