use std::path::{Path, PathBuf};

use directories::{BaseDirs, ProjectDirs};
use serde::Deserialize;
use thiserror::Error;

use crate::cli::Global;
use crate::runner::Ctx;

pub const TEMPLATE: &str = r#"# ff configuration

# Path to the ffmpeg binary. Leave unset to look it up in PATH.
# A leading ~ means your home directory. On Windows use single quotes so
# backslashes stay literal.
# ffmpeg = "/usr/local/bin/ffmpeg"

# Path to ffprobe (used by `ff probe`). If unset, ff looks for one next to
# the configured ffmpeg, then falls back to PATH.
# ffprobe = "/usr/local/bin/ffprobe"
"#;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("couldn't work out a config directory for this platform")]
    NoDir,
    #[error("config file not found: {}", .0.display())]
    Missing(PathBuf),
    #[error("couldn't read config file {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid config file {}", path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
}

impl Config {
    pub fn ffmpeg_path(&self) -> PathBuf {
        self.ffmpeg
            .as_deref()
            .map_or_else(|| "ffmpeg".into(), expand_home)
    }

    pub fn ffprobe_path(&self) -> PathBuf {
        if let Some(p) = &self.ffprobe {
            return expand_home(p);
        }
        if let Some(ff) = self.ffmpeg.as_deref().map(expand_home) {
            let mut sibling = ff.with_file_name("ffprobe");
            if let Some(ext) = ff.extension() {
                sibling.set_extension(ext);
            }
            if sibling.is_file() {
                return sibling;
            }
        }
        "ffprobe".into()
    }
}

/// Turns a leading `~` into the home directory (`~/bin/ffmpeg`, not `~user`).
fn expand_home(path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), BaseDirs::new()) {
        (Ok(rest), Some(dirs)) => dirs.home_dir().join(rest),
        _ => path.to_owned(),
    }
}

/// The explicit path if given, else the platform's config dir:
/// `~/.config/ff` (XDG), `~/Library/Application Support/tech.niceEli.ff`, or `%APPDATA%`.
pub fn locate(explicit: Option<&Path>) -> Result<PathBuf, ConfigError> {
    if let Some(p) = explicit {
        return Ok(p.to_owned());
    }
    ProjectDirs::from("tech", "niceEli", "ff")
        .map(|d| d.config_dir().join("config.toml"))
        .ok_or(ConfigError::NoDir)
}

/// `Ok(None)` means there's no file there.
pub fn load(path: &Path) -> Result<Option<Config>, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|source| ConfigError::Parse {
                path: path.to_owned(),
                source,
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

/// A missing default config is fine; a missing `--config` file isn't.
pub fn load_ctx(flags: Global, explicit: Option<&Path>) -> Result<Ctx, ConfigError> {
    let path = locate(explicit)?;
    let cfg = match load(&path)? {
        Some(c) => c,
        None if explicit.is_some() => return Err(ConfigError::Missing(path)),
        None => Config::default(),
    };
    Ok(Ctx {
        flags,
        ffmpeg: cfg.ffmpeg_path(),
        ffprobe: cfg.ffprobe_path(),
    })
}
