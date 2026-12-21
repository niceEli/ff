use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::commands::{
    audio::AudioArgs, completions::CompletionsArgs, compress::CompressArgs, config::ConfigArgs,
    convert::ConvertArgs, gif::GifArgs, probe::ProbeArgs, resize::ResizeArgs,
    thumbnail::ThumbnailArgs, trim::TrimArgs,
};

/// A sane front-end for ffmpeg.
#[derive(Parser)]
#[command(name = "ff", version, propagate_version = true)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,

    /// Use this config file instead of the default one
    #[arg(long, global = true, env = "FF_CONFIG", value_name = "PATH")]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

/// Flags that work on every subcommand.
#[derive(Args, Clone, Copy)]
pub struct Global {
    /// Print the ffmpeg command instead of running it
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// Overwrite the output file if it already exists
    #[arg(short, long, global = true)]
    pub force: bool,

    /// Show ffmpeg's full log output
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Convert a file to another format (picked from the output extension)
    Convert(ConvertArgs),
    /// Extract the audio track
    Audio(AudioArgs),
    /// Cut a section out of a file
    Trim(TrimArgs),
    /// Change the video resolution
    Resize(ResizeArgs),
    /// Shrink a video with sane codec/quality presets
    Compress(CompressArgs),
    /// Make a decent-looking GIF from a video
    Gif(GifArgs),
    /// Grab a single frame as an image
    Thumbnail(ThumbnailArgs),
    /// Show what's inside a media file
    Probe(ProbeArgs),
    /// Inspect or create the config file
    Config(ConfigArgs),
    /// Print a shell completion script
    Completions(CompletionsArgs),
}
