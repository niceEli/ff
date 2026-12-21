use std::path::PathBuf;

use clap::Args;

use crate::runner::{check_time, derived_output, Ctx, Job, RunError};

#[derive(Args)]
pub struct TrimArgs {
    /// File to cut
    pub input: PathBuf,
    /// Output file [default: next to the input]
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Where to start (e.g. 90, 1:30, 00:01:30.5)
    #[arg(short, long, default_value = "0")]
    pub start: String,
    /// Where to stop; leave out to go to the end
    #[arg(short, long, conflicts_with = "duration")]
    pub end: Option<String>,
    /// How long to keep, instead of an end time
    #[arg(short, long)]
    pub duration: Option<String>,
    /// Re-encode for frame-accurate cuts (default snaps to keyframes, but is instant)
    #[arg(long)]
    pub precise: bool,
}

pub fn run(a: TrimArgs, ctx: &Ctx) -> Result<(), RunError> {
    // catch typos and backwards ranges before ffmpeg turns them into a cryptic error
    let start = check_time("--start", &a.start)?;
    if let Some(end) = &a.end {
        if check_time("--end", end)? <= start {
            return Err(RunError::BadRange {
                start: a.start,
                end: end.clone(),
            });
        }
    }
    if let Some(d) = &a.duration {
        if check_time("--duration", d)? <= 0.0 {
            return Err(RunError::BadTime {
                flag: "--duration",
                value: d.clone(),
            });
        }
    }

    let output = a
        .output
        .unwrap_or_else(|| derived_output(&a.input, "trim", None));

    let mut pre = vec!["-ss".to_string(), a.start];
    if let Some(end) = a.end {
        pre.extend(["-to".into(), end]);
    }
    if let Some(d) = a.duration {
        pre.extend(["-t".into(), d]);
    }

    let mut job = Job::new(a.input, output).label("trim").pre(pre);
    if !a.precise {
        job = job.post(["-c", "copy", "-avoid_negative_ts", "make_zero"]);
    }
    job.run(ctx)
}
