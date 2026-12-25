#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Support {
    Supported,
    Partial,
    RequiresPrivilege,
    #[default]
    Unavailable,
}

impl Support {
    pub fn is_available(self) -> bool {
        matches!(self, Self::Supported | Self::Partial)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProcessCapabilities {
    pub list: Support,
    pub details: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProcessControlCapabilities {
    pub terminate: Support,
    pub kill: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkCapabilities {
    pub sockets: Support,
    pub ownership: Support,
    pub interfaces: Support,
    pub traffic: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ServiceCapabilities {
    pub list: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ServiceControlCapabilities {
    pub start: Support,
    pub stop: Support,
    pub restart: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StorageCapabilities {
    pub filesystems: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LogCapabilities {
    pub read: Support,
    pub follow: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemCapabilities {
    pub cpu: Support,
    pub memory: Support,
    pub swap: Support,
    pub load_average: Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlatformCapabilities {
    pub processes: ProcessCapabilities,
    pub process_control: ProcessControlCapabilities,
    pub network: NetworkCapabilities,
    pub services: ServiceCapabilities,
    pub service_control: ServiceControlCapabilities,
    pub storage: StorageCapabilities,
    pub logs: LogCapabilities,
    pub system: SystemCapabilities,
}
