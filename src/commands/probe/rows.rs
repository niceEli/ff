//! Turns streams and containers into plain `label, value` rows.
//! No styling in here, so it's easy to test.

use super::model::{Chapter, Format, Kind, Media, Stream};
use crate::ui;

pub type Row = (&'static str, String);

/// Tags that are bookkeeping noise unless `--all` is given.
const NOISY_FORMAT_TAGS: [&str; 5] = [
    "major_brand",
    "minor_version",
    "compatible_brands",
    "creation_time_ms",
    "duration",
];

pub fn container_rows(m: &Media) -> Vec<Row> {
    let f = &m.format;
    let mut rows: Vec<Row> = Vec::new();
    if let Some(title) = f.tags.get("title") {
        rows.push(("title", title.to_owned()));
    }
    if let Some(name) = container_name(f) {
        rows.push(("format", name.to_owned()));
    }
    if let Some(d) = f.duration {
        rows.push(("duration", ui::fmt_duration(d)));
    }
    if let Some(s) = f.size {
        rows.push(("size", ui::fmt_size(s as u64)));
    }
    if let Some(b) = f.bit_rate {
        rows.push(("bitrate", ui::fmt_bitrate(b)));
    }
    if let Some(start) = f.start_time.filter(|s| s.abs() >= 0.001) {
        rows.push(("start", format!("{start:.3}s")));
    }
    let counts = stream_counts(&m.streams);
    if !counts.is_empty() {
        rows.push(("streams", counts));
    }
    if !m.chapters.is_empty() {
        rows.push(("chapters", m.chapters.len().to_string()));
    }
    rows
}

fn container_name(f: &Format) -> Option<&str> {
    non_empty(&f.format_long_name).or_else(|| non_empty(&f.format_name))
}

fn non_empty(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|s| !s.is_empty())
}

/// `1 video · 2 audio · 3 subtitles`.
fn stream_counts(streams: &[Stream]) -> String {
    let kinds = [
        (Kind::Video, "video", "video"),
        (Kind::Audio, "audio", "audio"),
        (Kind::Subtitle, "subtitle", "subtitles"),
        (Kind::Attachment, "attachment", "attachments"),
        (Kind::Data, "data", "data"),
    ];
    kinds
        .iter()
        .filter_map(|(kind, one, many)| {
            let n = streams.iter().filter(|s| s.kind() == *kind).count();
            match n {
                0 => None,
                1 => Some(format!("1 {one}")),
                _ => Some(format!("{n} {many}")),
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Container-level metadata tags (artist, encoder, creation time...).
pub fn metadata_rows(f: &Format, all: bool) -> Vec<(String, String)> {
    f.tags
        .sorted()
        .into_iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("title"))
        .filter(|(k, _)| all || !NOISY_FORMAT_TAGS.iter().any(|n| k.eq_ignore_ascii_case(n)))
        .map(|(k, v)| (k.to_ascii_lowercase(), v.to_owned()))
        .collect()
}

pub fn stream_rows(s: &Stream, all: bool) -> Vec<Row> {
    let mut rows = match s.kind() {
        Kind::Video => video_rows(s),
        Kind::Audio => audio_rows(s),
        _ => Vec::new(),
    };
    if all {
        if let Some(long) = &s.codec_long_name {
            rows.insert(0, ("codec", long.clone()));
        }
    }
    rows
}

fn video_rows(s: &Stream) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    if let (Some(w), Some(h)) = (s.width, s.height) {
        let mut res = format!("{w}x{h}");
        if let Some(dar) = valid_ratio(&s.display_aspect_ratio) {
            res.push_str(&format!("  ({dar})"));
        }
        if let Some(sar) = valid_ratio(&s.sample_aspect_ratio).filter(|r| r != "1:1") {
            res.push_str(&format!("  SAR {sar}"));
        }
        rows.push(("resolution", res));
    }
    if let Some(deg) = s.rotation() {
        rows.push(("rotation", format!("{deg}°")));
    }
    if let Some(fps) = s.fps() {
        let mut text = format!("{} fps", ui::fmt_fps(fps));
        if s.is_variable_fps() {
            text.push_str("  (variable)");
        }
        rows.push(("frame rate", text));
    }
    if let Some(n) = s.nb_frames.filter(|n| *n > 0.0) {
        rows.push(("frames", format!("{n:.0}")));
    }
    if let Some(pix) = &s.pix_fmt {
        let depth = s
            .bit_depth()
            .map(|d| format!("  {d}-bit"))
            .unwrap_or_default();
        rows.push(("pixel fmt", format!("{pix}{depth}")));
    }
    if let Some(color) = color_summary(s) {
        rows.push(("color", color));
    }
    if let Some(hdr) = hdr_label(s) {
        rows.push(("hdr", hdr));
    }
    if let Some(order) = s
        .field_order
        .as_deref()
        .filter(|o| !matches!(*o, "progressive" | "unknown"))
    {
        rows.push(("scan", format!("interlaced ({order})")));
    }
    if let Some(profile) = profile_label(s) {
        rows.push(("profile", profile));
    }
    if let Some(b) = s.bitrate() {
        rows.push(("bitrate", ui::fmt_bitrate(b)));
    }
    rows
}

fn audio_rows(s: &Stream) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    if let Some(hz) = s.sample_rate.filter(|h| *h > 0.0) {
        rows.push(("sample rate", fmt_hz(hz)));
    }
    match (s.channel_layout.as_deref(), s.channels) {
        (Some(layout), Some(n)) => rows.push(("channels", format!("{layout}  ({n} ch)"))),
        (Some(layout), None) => rows.push(("channels", layout.to_owned())),
        (None, Some(n)) => rows.push(("channels", n.to_string())),
        (None, None) => {}
    }
    let depth = s.bit_depth().map(|d| format!("{d}-bit"));
    match (s.sample_fmt.as_deref().filter(|f| !f.is_empty()), depth) {
        (Some(fmt), Some(d)) => rows.push(("sample fmt", format!("{fmt}  {d}"))),
        (Some(fmt), None) => rows.push(("sample fmt", fmt.to_owned())),
        (None, Some(d)) => rows.push(("bit depth", d)),
        (None, None) => {}
    }
    if let Some(p) = s.profile.as_deref().filter(|p| *p != "unknown") {
        rows.push(("profile", p.to_owned()));
    }
    if let Some(b) = s.bitrate() {
        rows.push(("bitrate", ui::fmt_bitrate(b)));
    }
    rows
}

/// `16:9`, but not ffprobe's `0:1` / `N/A` placeholders.
fn valid_ratio(r: &Option<String>) -> Option<String> {
    let r = r.as_deref()?;
    let (a, b) = r.split_once(':')?;
    (a.parse::<u32>().ok()? > 0 && b.parse::<u32>().ok()? > 0).then(|| r.to_owned())
}

/// `bt709  limited`, with duplicates collapsed.
fn color_summary(s: &Stream) -> Option<String> {
    let range = s.color_range.as_deref().map(|r| match r {
        "tv" => "limited",
        "pc" => "full",
        other => other,
    });
    let mut parts: Vec<&str> = Vec::new();
    for p in [
        s.color_space.as_deref(),
        s.color_primaries.as_deref(),
        s.color_transfer.as_deref(),
        range,
    ]
    .into_iter()
    .flatten()
    .filter(|p| *p != "unknown")
    {
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    (!parts.is_empty()).then(|| parts.join("  "))
}

fn hdr_label(s: &Stream) -> Option<String> {
    let mut labels = Vec::new();
    match s.color_transfer.as_deref() {
        Some("smpte2084") => labels.push("HDR10 (PQ)"),
        Some("arib-std-b67") => labels.push("HLG"),
        _ => {}
    }
    if s.has_side_data("dovi") {
        labels.push("Dolby Vision");
    }
    (!labels.is_empty()).then(|| labels.join("  "))
}

/// `High @ L4.1`. Level numbering is codec specific, so only decode the ones we know.
fn profile_label(s: &Stream) -> Option<String> {
    let profile = s.profile.as_deref().filter(|p| *p != "unknown");
    let level = s
        .level
        .filter(|l| *l > 0)
        .and_then(|l| match s.codec_name.as_deref() {
            Some("h264") => Some(format!("L{:.1}", l as f64 / 10.0)),
            Some("hevc") => Some(format!("L{:.1}", l as f64 / 30.0)),
            _ => None,
        });
    match (profile, level) {
        (Some(p), Some(l)) => Some(format!("{p} @ {l}")),
        (Some(p), None) => Some(p.to_owned()),
        (None, Some(l)) => Some(l),
        (None, None) => None,
    }
}

/// `44.1 kHz`, `48 kHz`, `8000 Hz`.
fn fmt_hz(hz: f64) -> String {
    if hz >= 1000.0 {
        let khz = format!("{:.1}", hz / 1000.0);
        format!("{} kHz", khz.trim_end_matches('0').trim_end_matches('.'))
    } else {
        format!("{hz:.0} Hz")
    }
}

pub fn chapter_label(c: &Chapter) -> String {
    c.tags.get("title").unwrap_or("(untitled)").to_owned()
}
