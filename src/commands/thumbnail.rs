use std::path::PathBuf;

use clap::Args;

use crate::runner::{check_time, derived_output, Ctx, Job, RunError};

#[derive(Args)]
pub struct ThumbnailArgs {
    /// Video to grab a frame from
    pub input: PathBuf,
    /// Output image; extension decides the format [default: png next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Timestamp of the frame
    #[arg(short, long, default_value = "1")]
    pub at: String,
}

pub fn run(a: ThumbnailArgs, ctx: &Ctx) -> Result<(), RunError> {
    check_time("--at", &a.at)?;
    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "thumb", Some("png")));
    Job::new(a.input, output)
        .label("thumbnail")
        .spinner()
        .pre(["-ss".to_string(), a.at])
        .post(["-frames:v", "1", "-update", "1"])
        .run(ctx)
}
