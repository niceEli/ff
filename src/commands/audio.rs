use std::path::PathBuf;

use clap::{Args, ValueEnum};

use crate::runner::{derived_output, Ctx, Job, RunError};

#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Mp3,
    Aac,
    Opus,
    Flac,
    Wav,
}

impl Format {
    fn ext(self) -> &'static str {
        match self {
            Format::Mp3 => "mp3",
            Format::Aac => "m4a",
            Format::Opus => "opus",
            Format::Flac => "flac",
            Format::Wav => "wav",
        }
    }

    fn codec(self) -> &'static str {
        match self {
            Format::Mp3 => "libmp3lame",
            Format::Aac => "aac",
            Format::Opus => "libopus",
            Format::Flac => "flac",
            Format::Wav => "pcm_s16le",
        }
    }

    fn lossy(self) -> bool {
        matches!(self, Format::Mp3 | Format::Aac | Format::Opus)
    }
}

#[derive(Args)]
pub struct AudioArgs {
    /// Video (or audio) file to pull audio from
    pub input: PathBuf,
    /// Output file [default: next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Audio format
    #[arg(short = 't', long, value_enum, default_value = "mp3")]
    pub format: Format,
    /// Bitrate for lossy formats
    #[arg(short, long, default_value = "192k")]
    pub bitrate: String,
}

pub fn run(a: AudioArgs, ctx: &Ctx) -> Result<(), RunError> {
    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "audio", Some(a.format.ext())));
    let mut post = vec!["-vn", "-c:a", a.format.codec()];
    if a.format.lossy() {
        post.extend(["-b:a", a.bitrate.as_str()]);
    }
    Job::new(a.input, output)
        .label("extract")
        .post(post)
        .run(ctx)
}
