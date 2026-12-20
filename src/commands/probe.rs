use std::ffi::OsStr;
use std::path::PathBuf;

use clap::Args;
use serde_json::Value;
use thiserror::Error;

use crate::runner::{capture, Ctx, RunError};
use crate::ui::{self, TreeItem};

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
    let spinner = ui::spinner();
    spinner.set_message("reading media info");
    let result = capture(&ctx.ffprobe, args.into_iter().chain([a.input.as_os_str()]));
    spinner.finish_and_clear();
    let raw = result?;
    if a.json {
        print!("{raw}");
        return Ok(());
    }
    let v: Value = serde_json::from_str(&raw)?;
    print_summary(&a.input, &v);
    Ok(())
}

fn field(label: &str, value: String) -> String {
    format!("{} {}", ui::muted(format!("{label:<12}")), value)
}

fn print_summary(path: &std::path::Path, v: &Value) {
    let f = &v["format"];
    let mut rows: Vec<(&str, String)> = Vec::new();
    if let Some(name) = f["format_long_name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| f["format_name"].as_str().filter(|s| !s.is_empty()))
    {
        rows.push(("format", name.to_string()));
    }
    if let Some(d) = num(&f["duration"]) {
        rows.push(("duration", ui::fmt_duration(d)));
    }
    if let Some(s) = num(&f["size"]) {
        rows.push(("size", ui::fmt_size(s as u64)));
    }
    if let Some(b) = num(&f["bit_rate"]) {
        rows.push(("bitrate", ui::fmt_bitrate(b)));
    }
    ui::print_box(&path.display().to_string(), &rows);

    let mut items = Vec::new();
    for s in v["streams"].as_array().into_iter().flatten() {
        let kind = s["codec_type"].as_str().unwrap_or("?");
        let codec = s["codec_name"].as_str().unwrap_or("?");
        let idx = s["index"].as_u64().unwrap_or(0);

        let mut item = TreeItem::new(format!(
            "{} {} {} {}",
            ui::muted(format!("#{idx}")),
            ui::accent(kind),
            ui::muted("·"),
            ui::strong(codec)
        ));
        if let (Some(w), Some(h)) = (s["width"].as_u64(), s["height"].as_u64()) {
            item.children.push(TreeItem::new(field(
                "resolution",
                ui::strong(format!("{w}x{h}")).to_string(),
            )));
        }
        if kind == "video" {
            if let Some(fps) = s["r_frame_rate"].as_str().and_then(parse_rate) {
                item.children.push(TreeItem::new(field(
                    "frame rate",
                    ui::strong(format!("{fps:.2} fps")).to_string(),
                )));
            }
        }
        if let Some(sr) = num(&s["sample_rate"]) {
            item.children.push(TreeItem::new(field(
                "sample rate",
                ui::strong(format!("{sr:.0} Hz")).to_string(),
            )));
        }
        if let Some(l) = s["channel_layout"].as_str() {
            item.children
                .push(TreeItem::new(field("channels", ui::strong(l).to_string())));
        } else if let Some(c) = s["channels"].as_u64() {
            item.children.push(TreeItem::new(field(
                "channels",
                ui::strong(c.to_string()).to_string(),
            )));
        }
        if let Some(b) = num(&s["bit_rate"]) {
            item.children.push(TreeItem::new(field(
                "bitrate",
                ui::strong(ui::fmt_bitrate(b)).to_string(),
            )));
        }
        if let Some(lang) = s["tags"]["language"].as_str() {
            item.children.push(TreeItem::new(field(
                "language",
                ui::strong(lang).to_string(),
            )));
        }
        items.push(item);
    }
    if !items.is_empty() {
        println!();
        ui::print_tree(&ui::accent("streams").to_string(), &items);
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
