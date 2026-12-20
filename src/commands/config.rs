use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use thiserror::Error;

use crate::cli::Global;
use crate::config::{self, Config, ConfigError};

#[derive(Debug, Error)]
pub enum ConfigCmdError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("config file already exists: {} (use --force to overwrite)", .0.display())]
    Exists(PathBuf),
    #[error("couldn't write {}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: Action,
}

#[derive(Subcommand)]
pub enum Action {
    /// Print where the config file lives
    Path,
    /// Show the settings ff will actually use
    Show,
    /// Write a commented starter config file
    Init,
}

pub fn run(a: ConfigArgs, g: Global, explicit: Option<&Path>) -> Result<(), ConfigCmdError> {
    let path = config::locate(explicit)?;
    match a.action {
        Action::Path => println!("{}", path.display()),
        Action::Show => show(&path)?,
        Action::Init => init(&path, g)?,
    }
    Ok(())
}

fn show(path: &Path) -> Result<(), ConfigCmdError> {
    let (cfg, found) = match config::load(path)? {
        Some(c) => (c, true),
        None => (Config::default(), false),
    };
    let note = if found { "" } else { " (not found, using defaults)" };
    println!("config   {}{note}", path.display());
    println!("ffmpeg   {}{}", cfg.ffmpeg_path().display(), unset(&cfg.ffmpeg));
    println!("ffprobe  {}{}", cfg.ffprobe_path().display(), unset(&cfg.ffprobe));
    Ok(())
}

fn unset(v: &Option<PathBuf>) -> &'static str {
    if v.is_none() {
        " (default)"
    } else {
        ""
    }
}

fn init(path: &Path, g: Global) -> Result<(), ConfigCmdError> {
    if g.dry_run {
        println!("would write {}", path.display());
        return Ok(());
    }
    if path.exists() && !g.force {
        return Err(ConfigCmdError::Exists(path.to_owned()));
    }
    let write = |source| ConfigCmdError::Write {
        path: path.to_owned(),
        source,
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(write)?;
    }
    std::fs::write(path, config::TEMPLATE).map_err(write)?;
    println!("-> {}", path.display());
    Ok(())
}
