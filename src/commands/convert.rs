use std::path::PathBuf;

use clap::Args;

use crate::runner::{Ctx, Job, RunError};

#[derive(Args)]
pub struct ConvertArgs {
    /// File to convert
    pub input: PathBuf,
    /// Where to write it; the extension decides the format
    pub output: PathBuf,
    /// Just repackage the streams, don't re-encode (fast, lossless)
    #[arg(long)]
    pub copy: bool,
}

pub fn run(a: ConvertArgs, ctx: &Ctx) -> Result<(), RunError> {
    let mut job = Job::new(a.input, a.output);
    if a.copy {
        job = job.post(["-c", "copy"]);
    }
    job.label("convert").run(ctx)
}
