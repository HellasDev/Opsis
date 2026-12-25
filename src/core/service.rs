#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServiceId {
    pub scope: ServiceScope,
    pub native_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ServiceScope {
    System,
    User,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceInfo {
    pub id: ServiceId,
    pub display_name: String,
    pub description: Option<String>,
    pub state: ServiceState,
    pub state_detail: Option<String>,
    pub log_source: Option<crate::core::LogSourceId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Active,
    Inactive,
    Failed,
    Activating,
    Deactivating,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}

impl ServiceAction {
    pub fn verb(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Stop => "Stop",
            Self::Restart => "Restart",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceControlOutcome {
    /// The manager accepted the request; authoritative snapshots confirm the state.
    Requested,
}
