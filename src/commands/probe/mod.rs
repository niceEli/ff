//! `ff probe`: a readable summary of what's inside a media file.

mod model;
mod render;
mod rows;
#[cfg(test)]
mod tests;

use std::ffi::OsStr;
use std::path::PathBuf;

use clap::Args;
use thiserror::Error;

use crate::runner::{capture, Ctx, RunError};
use crate::ui;

#[derive(Debug, Error)]
pub enum ProbeError {
    #[error(transparent)]
    Run(#[from] RunError),
    #[error("ffprobe couldn't read {} (is it a media file?)", .0.display())]
    Unreadable(PathBuf),
    #[error("ffprobe gave back something that isn't valid JSON")]
    Parse(#[from] serde_json::Error),
}

#[derive(Args)]
pub struct ProbeArgs {
    /// File to inspect
    pub input: PathBuf,
    /// Dump ffprobe's raw JSON instead of the summary
    #[arg(long)]
    pub json: bool,
    /// Show everything: all tags, every chapter, codec names, attachments
    #[arg(short, long, conflicts_with = "json")]
    pub all: bool,
}

pub fn run(a: ProbeArgs, ctx: &Ctx) -> Result<(), ProbeError> {
    if !a.input.exists() {
        return Err(RunError::MissingInput(a.input).into());
    }
    let args = [
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        "-show_chapters",
    ]
    .map(OsStr::new);
    let spinner = ui::spinner();
    spinner.set_message("reading media info");
    let result = capture(&ctx.ffprobe, args.into_iter().chain([a.input.as_os_str()]));
    spinner.finish_and_clear();
    let raw = match result {
        Err(RunError::Failed { .. }) => return Err(ProbeError::Unreadable(a.input)),
        other => other?,
    };
    if a.json {
        print!("{raw}");
        return Ok(());
    }
    let media: model::Media = serde_json::from_str(&raw)?;
    render::print(&a.input, &media, a.all);
    Ok(())
}
