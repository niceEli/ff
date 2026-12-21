use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use clap::{Args, Subcommand};
use thiserror::Error;

use crate::cli::Global;
use crate::config::{self, Config, ConfigError};
use crate::ui::{self, TreeItem};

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
    let key = |s: &str| ui::muted(format!("{s:<8}")).to_string();

    let mut file_row = format!("{}{}", key("file"), ui::accent(path.display()));
    if !found {
        file_row.push_str(&format!("  {}", ui::muted("(not found · using defaults)")));
    }
    let tool_row = |label: &str, program: &Path, default: bool| {
        let mut row = format!("{}{}", key(label), ui::accent(program.display()));
        if default {
            row.push_str(&format!("  {}", ui::muted("(default)")));
        }
        match tool_version(program) {
            Some(v) => row.push_str(&format!("  {} {}", ui::muted("·"), ui::strong(v))),
            None => row.push_str(&format!("  {}", ui::warn("not found"))),
        }
        TreeItem::new(row)
    };

    let items = vec![
        TreeItem::new(file_row),
        tool_row("ffmpeg", &cfg.ffmpeg_path(), cfg.ffmpeg.is_none()),
        tool_row("ffprobe", &cfg.ffprobe_path(), cfg.ffprobe.is_none()),
    ];
    let root = format!("{} {}", ui::accent("◆"), ui::strong("config"));
    ui::print_tree(&root, &items);
    Ok(())
}

fn init(path: &Path, g: Global) -> Result<(), ConfigCmdError> {
    if g.dry_run {
        println!(
            "  {} would write {}",
            ui::muted("◇"),
            ui::accent(path.display())
        );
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
    println!(
        "  {} {} {}",
        ui::good("✔"),
        ui::strong("wrote"),
        ui::accent(path.display())
    );
    Ok(())
}

/// `6.1.1` from `ffmpeg version 6.1.1 Copyright ...`; `None` if it won't run.
fn tool_version(program: &Path) -> Option<String> {
    let out = Command::new(program)
        .arg("-version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?;
    Some(line.split_whitespace().nth(2)?.to_owned())
}
