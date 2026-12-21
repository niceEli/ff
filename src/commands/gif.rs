use std::path::PathBuf;

use clap::Args;

use crate::runner::{check_time, derived_output, Ctx, Job, RunError};

#[derive(Args)]
pub struct GifArgs {
    /// Video to turn into a GIF
    pub input: PathBuf,
    /// Output file [default: next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Frames per second
    #[arg(long, default_value_t = 15)]
    pub fps: u32,
    /// Width in pixels (height follows the aspect ratio)
    #[arg(short = 'W', long, default_value_t = 480)]
    pub width: u32,
    /// Where to start
    #[arg(short, long)]
    pub start: Option<String>,
    /// How long the GIF should be
    #[arg(short, long)]
    pub duration: Option<String>,
}

pub fn run(a: GifArgs, ctx: &Ctx) -> Result<(), RunError> {
    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "clip", Some("gif")));

    let mut pre = Vec::new();
    if let Some(s) = a.start {
        check_time("--start", &s)?;
        pre.extend(["-ss".to_string(), s]);
    }
    if let Some(d) = a.duration {
        check_time("--duration", &d)?;
        pre.extend(["-t".to_string(), d]);
    }

    // one pass: build a palette from the clip itself (weighted toward what changes
    // between frames), then dither with it. Never upscales past the source width.
    let filter = format!(
        "fps={},scale='min({},iw)':-2:flags=lanczos,split[a][b];\
         [a]palettegen=stats_mode=diff[p];\
         [b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle",
        a.fps, a.width
    );
    Job::new(a.input, output)
        .label("gif")
        .pre(pre)
        .post(["-vf".to_string(), filter, "-loop".into(), "0".into()])
        .run(ctx)
}
