use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use directories::ProjectDirs;
use serde::Deserialize;

pub const SCHEMA_VERSION: u32 = 1;
pub const MIN_INTERVAL_MS: u64 = 500;
pub const MAX_INTERVAL_MS: u64 = 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum UnicodeMode {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum StartupTab {
    #[default]
    Overview,
    Processes,
    Network,
    Services,
    Storage,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub color: ColorMode,
    pub unicode: UnicodeMode,
    pub startup_tab: StartupTab,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            color: ColorMode::Auto,
            unicode: UnicodeMode::Auto,
            startup_tab: StartupTab::Overview,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RefreshConfig {
    pub system_ms: u64,
    pub processes_ms: u64,
    pub network_ms: u64,
    pub services_ms: u64,
    pub storage_ms: u64,
    pub logs_ms: u64,
}

impl Default for RefreshConfig {
    fn default() -> Self {
        Self {
            system_ms: 2_000,
            processes_ms: 2_000,
            network_ms: 3_000,
            services_ms: 10_000,
            storage_ms: 10_000,
            logs_ms: 1_000,
        }
    }
}

impl RefreshConfig {
    pub fn validate(&self) -> Result<()> {
        for (name, value) in [
            ("system_ms", self.system_ms),
            ("processes_ms", self.processes_ms),
            ("network_ms", self.network_ms),
            ("services_ms", self.services_ms),
            ("storage_ms", self.storage_ms),
            ("logs_ms", self.logs_ms),
        ] {
            if !(MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&value) {
                bail!(
                    "refresh.{name} must be between {MIN_INTERVAL_MS} and {MAX_INTERVAL_MS} ms (got {value})"
                );
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub ui: UiConfig,
    pub refresh: RefreshConfig,
    pub source: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct CliOverrides {
    pub color: Option<ColorMode>,
    pub unicode: Option<UnicodeMode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    schema_version: u32,
    #[serde(default)]
    ui: UiConfig,
    #[serde(default)]
    refresh: RefreshConfig,
}

pub fn load(explicit: Option<&Path>, overrides: CliOverrides) -> Result<Config> {
    let (file, source) = match explicit {
        Some(path) => {
            let text = fs::read_to_string(path)
                .with_context(|| format!("cannot read config {}", path.display()))?;
            (
                parse(&text).with_context(|| format!("invalid config {}", path.display()))?,
                Some(path.to_path_buf()),
            )
        }
        None => match default_path() {
            Some(path) if path.exists() => {
                let text = fs::read_to_string(&path)
                    .with_context(|| format!("cannot read config {}", path.display()))?;
                (
                    parse(&text).with_context(|| format!("invalid config {}", path.display()))?,
                    Some(path),
                )
            }
            _ => (
                parse_file_config(FileConfig {
                    schema_version: SCHEMA_VERSION,
                    ui: UiConfig::default(),
                    refresh: RefreshConfig::default(),
                })?,
                None,
            ),
        },
    };

    let mut config = file;
    if let Some(color) = overrides.color {
        config.ui.color = color;
    }
    if let Some(unicode) = overrides.unicode {
        config.ui.unicode = unicode;
    }
    config.source = source;
    Ok(config)
}

fn parse(text: &str) -> Result<Config> {
    let file: FileConfig = toml::from_str(text)?;
    parse_file_config(file)
}

fn parse_file_config(file: FileConfig) -> Result<Config> {
    if file.schema_version != SCHEMA_VERSION {
        bail!(
            "unsupported config schema_version {} (expected {SCHEMA_VERSION})",
            file.schema_version
        );
    }
    file.refresh.validate()?;
    Ok(Config {
        ui: file.ui,
        refresh: file.refresh,
        source: None,
    })
}

pub fn default_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "HellasDev", "Opsis").map(|dirs| dirs.config_dir().join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_specification() {
        let c = parse_file_config(FileConfig {
            schema_version: 1,
            ui: UiConfig::default(),
            refresh: RefreshConfig::default(),
        })
        .unwrap();
        assert_eq!(c.ui.startup_tab, StartupTab::Overview);
        assert_eq!(c.refresh.processes_ms, 2_000);
        assert_eq!(c.refresh.storage_ms, 10_000);
    }

    #[test]
    fn explicit_values_override_defaults() {
        let c = parse(
            r#"
schema_version = 1
[ui]
color = "never"
unicode = "always"
startup_tab = "processes"
[refresh]
processes_ms = 750
"#,
        )
        .unwrap();
        assert_eq!(c.ui.color, ColorMode::Never);
        assert_eq!(c.ui.unicode, UnicodeMode::Always);
        assert_eq!(c.ui.startup_tab, StartupTab::Processes);
        assert_eq!(c.refresh.processes_ms, 750);
        assert_eq!(c.refresh.network_ms, 3_000);
    }

    #[test]
    fn invalid_intervals_and_unknown_keys_fail() {
        let bad_interval = r#"schema_version = 1
[refresh]
system_ms = 10
"#;
        assert!(parse(bad_interval).is_err());
        assert!(parse("schema_version = 1\nunknown = true\n").is_err());
        assert!(parse("schema_version = 2\n").is_err());
    }
}
