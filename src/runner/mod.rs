//! Building and running ffmpeg: jobs, progress parsing, summaries.

mod job;
mod progress;
mod summary;
mod util;

use std::path::PathBuf;
use std::process::ExitStatus;

use thiserror::Error;

use crate::cli::Global;

pub use job::Job;
pub use util::{capture, check_time, derived_output};

#[derive(Debug, Error)]
pub enum RunError {
    #[error("couldn't find `{0}`, is it installed? (you can set its path in the config file)")]
    NotFound(String),
    #[error("failed to launch {program}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed while waiting for {program}")]
    Wait {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{program} exited with {status}")]
    Failed { program: String, status: ExitStatus },
    #[error("input file not found: {}", .0.display())]
    MissingInput(PathBuf),
    #[error("input is not a file: {}", .0.display())]
    NotAFile(PathBuf),
    #[error("output already exists: {} (use --force to overwrite)", .0.display())]
    OutputExists(PathBuf),
    #[error("input and output are the same file: {}", .0.display())]
    SameFile(PathBuf),
    #[error("couldn't create output directory {}", path.display())]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid time for {flag}: `{value}` (try 90, 1:30 or 00:01:30.5)")]
    BadTime { flag: &'static str, value: String },
    #[error("the end ({end}) has to come after the start ({start})")]
    BadRange { start: String, end: String },
}

/// Everything a command needs to run: flags plus resolved tool paths.
pub struct Ctx {
    pub flags: Global,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}
