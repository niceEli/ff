mod cli;
mod commands;
mod config;
mod runner;
mod ui;

use std::error::Error;
use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches};

use cli::{Cli, Command};
use commands::config as config_cmd;
use commands::{audio, completions, compress, convert, gif, probe, resize, thumbnail, trim};

fn main() -> ExitCode {
    restore_sigpipe();
    ui::init();
    let cli = parse();
    match dispatch(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("  {} {}", ui::bad("✖ error:"), e);
            let mut source = e.source();
            while let Some(s) = source {
                eprintln!("  {} {}", ui::muted("╰─ caused by:"), ui::muted(s));
                source = s.source();
            }
            ExitCode::FAILURE
        }
    }
}

fn parse() -> Cli {
    let mut cmd = Cli::command().styles(ui::clap_styles());
    let matches = cmd.get_matches_mut();
    Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit())
}

fn dispatch(cli: Cli) -> Result<(), Box<dyn Error>> {
    let g = cli.global;
    let explicit = cli.config.as_deref();
    // loaded lazily so `ff config ...` still works when the config is broken
    let ctx = || config::load_ctx(g, explicit);
    match cli.command {
        Command::Convert(a) => convert::run(a, &ctx()?)?,
        Command::Audio(a) => audio::run(a, &ctx()?)?,
        Command::Trim(a) => trim::run(a, &ctx()?)?,
        Command::Resize(a) => resize::run(a, &ctx()?)?,
        Command::Compress(a) => compress::run(a, &ctx()?)?,
        Command::Gif(a) => gif::run(a, &ctx()?)?,
        Command::Thumbnail(a) => thumbnail::run(a, &ctx()?)?,
        Command::Probe(a) => probe::run(a, &ctx()?)?,
        Command::Config(a) => config_cmd::run(a, g, explicit)?,
        Command::Completions(a) => completions::run(a),
    }
    Ok(())
}

/// Rust ignores SIGPIPE, so `ff probe x | head` would panic on a closed pipe.
/// Restore the default so we just exit quietly like any other CLI tool.
#[cfg(unix)]
fn restore_sigpipe() {
    // SAFETY: resetting a signal disposition to its default has no preconditions.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn restore_sigpipe() {}
