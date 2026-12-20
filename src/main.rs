mod cli;
mod commands;
mod config;
mod runner;

use std::error::Error;
use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command};
use commands::config as config_cmd;
use commands::{audio, compress, convert, gif, probe, resize, thumbnail, trim};

fn main() -> ExitCode {
    let cli = Cli::parse();
    match dispatch(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            let mut source = e.source();
            while let Some(s) = source {
                eprintln!("  caused by: {s}");
                source = s.source();
            }
            ExitCode::FAILURE
        }
    }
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
    }
    Ok(())
}
