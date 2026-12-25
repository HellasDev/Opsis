use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use opsis::app::App;
use opsis::app::refresh::native_platform_factory;
use opsis::config::{self, CliOverrides, ColorMode, UnicodeMode};
use opsis::terminal::{self, DisplayProfile, TerminalSession};

#[derive(Debug, Parser)]
#[command(
    name = "opsis",
    version,
    about = "Cross-platform terminal host inspection for developers and sysadmins"
)]
struct Cli {
    /// Load configuration from this file instead of the per-user default.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Control colour output.
    #[arg(long, value_enum, value_name = "MODE")]
    color: Option<ColorMode>,

    /// Control Unicode or ASCII-safe glyphs.
    #[arg(long, value_enum, value_name = "MODE")]
    unicode: Option<UnicodeMode>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let config = match config::load(
        cli.config.as_deref(),
        CliOverrides {
            color: cli.color,
            unicode: cli.unicode,
        },
    ) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("opsis: {error:#}");
            return ExitCode::from(2);
        }
    };

    if let Err(message) = terminal::require_interactive() {
        eprintln!("opsis: {message}");
        return ExitCode::from(2);
    }

    let profile = DisplayProfile::detect(&config.ui);
    let mut app = match App::new(config, profile, native_platform_factory()) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("opsis: could not start collectors: {error}");
            return ExitCode::from(1);
        }
    };
    let mut session = match TerminalSession::enter() {
        Ok(session) => session,
        Err(error) => {
            eprintln!("opsis: could not initialize terminal: {error}");
            return ExitCode::from(1);
        }
    };

    match app.run(&mut session) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("opsis: runtime error: {error}");
            ExitCode::from(1)
        }
    }
}
