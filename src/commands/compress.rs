use std::path::PathBuf;

use clap::{Args, ValueEnum};

use crate::runner::{derived_output, Ctx, Job, RunError};

#[derive(Clone, Copy, ValueEnum)]
pub enum Codec {
    H264,
    H265,
    Av1,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Quality {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Speed {
    Fast,
    Medium,
    Slow,
}

impl Codec {
    fn lib(self) -> &'static str {
        match self {
            Codec::H264 => "libx264",
            Codec::H265 => "libx265",
            Codec::Av1 => "libsvtav1",
        }
    }

    /// Slower presets squeeze out smaller files at the same quality.
    fn preset(self, s: Speed) -> &'static str {
        match (self, s) {
            (Codec::Av1, Speed::Fast) => "10",
            (Codec::Av1, Speed::Medium) => "6",
            (Codec::Av1, Speed::Slow) => "4",
            (_, Speed::Fast) => "fast",
            (_, Speed::Medium) => "medium",
            (_, Speed::Slow) => "slow",
        }
    }

    fn crf(self, q: Quality) -> &'static str {
        match (self, q) {
            (Codec::H264, Quality::Low) => "28",
            (Codec::H264, Quality::Medium) => "23",
            (Codec::H264, Quality::High) => "18",
            (Codec::H265, Quality::Low) => "32",
            (Codec::H265, Quality::Medium) => "28",
            (Codec::H265, Quality::High) => "23",
            (Codec::Av1, Quality::Low) => "38",
            (Codec::Av1, Quality::Medium) => "32",
            (Codec::Av1, Quality::High) => "26",
        }
    }
}

#[derive(Args)]
pub struct CompressArgs {
    /// Video to compress
    pub input: PathBuf,
    /// Output file [default: next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Video codec
    #[arg(short, long, value_enum, default_value = "h264")]
    pub codec: Codec,
    /// Quality level (lower quality = smaller file)
    #[arg(short, long, value_enum, default_value = "medium")]
    pub quality: Quality,
    /// Encoding speed: slower takes longer but makes smaller files
    #[arg(short, long, value_enum, default_value = "medium")]
    pub preset: Speed,
}

pub fn run(a: CompressArgs, ctx: &Ctx) -> Result<(), RunError> {
    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "compressed", Some("mp4")));
    let mut post = vec![
        "-c:v",
        a.codec.lib(),
        "-crf",
        a.codec.crf(a.quality),
        "-preset",
        a.codec.preset(a.preset),
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "128k",
        "-movflags",
        "+faststart",
    ];
    if matches!(a.codec, Codec::H265) {
        // hvc1 so Apple players accept it; x265 is chatty by default
        post.extend(["-tag:v", "hvc1", "-x265-params", "log-level=error"]);
    }
    Job::new(a.input, output)
        .label("compress")
        .post(post)
        .run(ctx)
}
