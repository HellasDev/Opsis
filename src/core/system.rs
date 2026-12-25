use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, PartialEq)]
pub struct SystemSnapshot {
    pub hostname: Option<String>,
    pub os_display: Option<String>,
    pub uptime: Option<Duration>,
    pub load_average: Option<LoadAverage>,
    pub cpu: Option<CpuSummary>,
    pub memory: Option<MemoryInfo>,
    pub captured_at: SystemTime,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuSummary {
    pub logical_count: Option<u32>,
    /// Aggregate utilization from 0.0 through 100.0.
    pub usage_percent: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: Option<u64>,
    pub swap_total_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
}
