use std::path::PathBuf;

use clap::Args;

use crate::runner::{derived_output, Ctx, Job, RunError};

#[derive(Args)]
pub struct ResizeArgs {
    /// Video to resize
    pub input: PathBuf,
    /// Output file [default: next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Target width in pixels (height follows the aspect ratio)
    #[arg(short = 'W', long, required_unless_present = "height")]
    pub width: Option<u32>,
    /// Target height in pixels (width follows the aspect ratio)
    #[arg(short = 'H', long)]
    pub height: Option<u32>,
}

pub fn run(a: ResizeArgs, ctx: &Ctx) -> Result<(), RunError> {
    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "resized", None));
    // -2 keeps the aspect ratio and rounds to an even number (codecs need that)
    let w = a.width.map_or("-2".to_string(), |w| w.to_string());
    let h = a.height.map_or("-2".to_string(), |h| h.to_string());
    Job::new(a.input, output)
        .label("resize")
        .post(["-vf".to_string(), format!("scale={w}:{h}")])
        .post(["-c:a", "copy"])
        .run(ctx)
}
