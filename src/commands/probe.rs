use std::ffi::OsStr;
use std::path::PathBuf;

use clap::Args;
use serde_json::Value;
use thiserror::Error;

use crate::runner::{capture, Ctx, RunError};

#[derive(Debug, Error)]
pub enum ProbeError {
    #[error(transparent)]
    Run(#[from] RunError),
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
    ]
    .map(OsStr::new);
    let raw = capture(&ctx.ffprobe, args.into_iter().chain([a.input.as_os_str()]))?;
    if a.json {
        print!("{raw}");
        return Ok(());
    }
    let v: Value = serde_json::from_str(&raw)?;
    print_summary(&a.input, &v);
    Ok(())
}

fn print_summary(path: &std::path::Path, v: &Value) {
    let f = &v["format"];
    let mut head = vec![];
    if let Some(d) = num(&f["duration"]) {
        head.push(fmt_duration(d));
    }
    if let Some(s) = num(&f["size"]) {
        head.push(format!("{:.1} MB", s / 1e6));
    }
    if let Some(b) = num(&f["bit_rate"]) {
        head.push(format!("{:.0} kb/s", b / 1e3));
    }
    println!("{}  ({})", path.display(), head.join(", "));

    for s in v["streams"].as_array().into_iter().flatten() {
        let kind = s["codec_type"].as_str().unwrap_or("?");
        let codec = s["codec_name"].as_str().unwrap_or("?");
        let mut parts = vec![];
        if let (Some(w), Some(h)) = (s["width"].as_u64(), s["height"].as_u64()) {
            parts.push(format!("{w}x{h}"));
        }
        if kind == "video" {
            if let Some(fps) = s["r_frame_rate"].as_str().and_then(parse_rate) {
                parts.push(format!("{fps:.2} fps"));
            }
        }
        if let Some(sr) = num(&s["sample_rate"]) {
            parts.push(format!("{sr:.0} Hz"));
        }
        if let Some(l) = s["channel_layout"].as_str() {
            parts.push(l.to_string());
        }
        if let Some(b) = num(&s["bit_rate"]) {
            parts.push(format!("{:.0} kb/s", b / 1e3));
        }
        let idx = s["index"].as_u64().unwrap_or(0);
        println!("  #{idx} {kind:<8} {codec:<10} {}", parts.join("  "));
    }
}

/// ffprobe sends most numbers as strings.
fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

fn parse_rate(r: &str) -> Option<f64> {
    let (n, d) = r.split_once('/')?;
    let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
    (d != 0.0).then(|| n / d)
}

fn fmt_duration(secs: f64) -> String {
    let h = (secs / 3600.0) as u64;
    let m = ((secs % 3600.0) / 60.0) as u64;
    let s = secs % 60.0;
    format!("{h:02}:{m:02}:{s:04.1}")
}
