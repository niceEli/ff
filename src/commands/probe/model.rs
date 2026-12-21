//! Typed view of ffprobe's JSON. Everything is optional because containers
//! are wildly inconsistent about what they report.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer};

/// ffprobe sends most numbers as strings (`"duration": "5.061000"`).
fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Num {
        Float(f64),
        Text(String),
    }
    Ok(match Option::<Num>::deserialize(d)? {
        Some(Num::Float(f)) => Some(f),
        Some(Num::Text(s)) => s.trim().parse().ok(),
        None => None,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(transparent)]
pub struct Tags(HashMap<String, String>);

impl Tags {
    /// Tag names vary in case between containers (`title`, `TITLE`).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.trim().is_empty())
    }

    /// All tags, sorted by name, for stable output.
    pub fn sorted(&self) -> Vec<(&str, &str)> {
        let mut all: Vec<_> = self
            .0
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        all.sort_by_key(|(k, _)| k.to_ascii_lowercase());
        all
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Media {
    #[serde(default)]
    pub format: Format,
    #[serde(default)]
    pub streams: Vec<Stream>,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Format {
    pub format_name: Option<String>,
    pub format_long_name: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub duration: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub start_time: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub size: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub bit_rate: Option<f64>,
    #[serde(default)]
    pub tags: Tags,
}

#[derive(Debug, Default, Deserialize)]
pub struct SideData {
    pub side_data_type: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub rotation: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Stream {
    #[serde(default)]
    pub index: u32,
    pub codec_type: Option<String>,
    pub codec_name: Option<String>,
    pub codec_long_name: Option<String>,
    pub profile: Option<String>,
    pub level: Option<i64>,

    // video
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub sample_aspect_ratio: Option<String>,
    pub display_aspect_ratio: Option<String>,
    pub pix_fmt: Option<String>,
    pub field_order: Option<String>,
    pub r_frame_rate: Option<String>,
    pub avg_frame_rate: Option<String>,
    pub color_range: Option<String>,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    pub color_primaries: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub nb_frames: Option<f64>,

    // audio
    pub sample_fmt: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    pub sample_rate: Option<f64>,
    pub channels: Option<u32>,
    pub channel_layout: Option<String>,
    pub bits_per_sample: Option<u32>,

    // shared
    #[serde(default, deserialize_with = "lenient")]
    pub bits_per_raw_sample: Option<f64>,
    #[serde(default, deserialize_with = "lenient")]
    pub bit_rate: Option<f64>,
    #[serde(default)]
    pub disposition: HashMap<String, i64>,
    #[serde(default)]
    pub tags: Tags,
    #[serde(default)]
    pub side_data_list: Vec<SideData>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chapter {
    #[serde(default, deserialize_with = "lenient")]
    pub start_time: Option<f64>,
    #[serde(default)]
    pub tags: Tags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Video,
    Audio,
    Subtitle,
    Attachment,
    Data,
    Other,
}

impl Stream {
    pub fn kind(&self) -> Kind {
        match self.codec_type.as_deref() {
            Some("video") => Kind::Video,
            Some("audio") => Kind::Audio,
            Some("subtitle") => Kind::Subtitle,
            Some("attachment") => Kind::Attachment,
            Some("data") => Kind::Data,
            _ => Kind::Other,
        }
    }

    fn flag(&self, name: &str) -> bool {
        self.disposition.get(name).is_some_and(|v| *v != 0)
    }

    /// Human-readable disposition flags, in a stable order.
    pub fn flags(&self) -> Vec<&'static str> {
        [
            ("default", "default"),
            ("forced", "forced"),
            ("hearing_impaired", "SDH"),
            ("captions", "CC"),
            ("comment", "commentary"),
            ("descriptions", "descriptive"),
            ("dub", "dub"),
            ("original", "original"),
            ("attached_pic", "cover art"),
        ]
        .into_iter()
        .filter(|(key, _)| self.flag(key))
        .map(|(_, label)| label)
        .collect()
    }

    /// The stream's own bitrate, falling back to the `BPS` tag mkvmerge writes.
    pub fn bitrate(&self) -> Option<f64> {
        self.bit_rate
            .or_else(|| self.tags.get("BPS")?.trim().parse().ok())
            .filter(|b| *b > 0.0)
    }

    pub fn language(&self) -> Option<&str> {
        self.tags.get("language").filter(|l| *l != "und")
    }

    pub fn title(&self) -> Option<&str> {
        self.tags.get("title")
    }

    /// Average frame rate, or the container's guess when that's missing.
    pub fn fps(&self) -> Option<f64> {
        let rate = |s: &Option<String>| s.as_deref().and_then(parse_rate);
        rate(&self.avg_frame_rate).or_else(|| rate(&self.r_frame_rate))
    }

    /// True when the average and nominal rates disagree noticeably.
    pub fn is_variable_fps(&self) -> bool {
        let rate = |s: &Option<String>| s.as_deref().and_then(parse_rate);
        match (rate(&self.avg_frame_rate), rate(&self.r_frame_rate)) {
            (Some(avg), Some(nominal)) => (avg - nominal).abs() / nominal > 0.02,
            _ => false,
        }
    }

    /// Degrees the player will rotate this stream by (phone videos).
    pub fn rotation(&self) -> Option<i64> {
        let deg = self.side_data_list.iter().find_map(|s| s.rotation)?;
        let deg = (-deg).rem_euclid(360.0).round() as i64;
        (deg != 0).then_some(deg)
    }

    pub fn has_side_data(&self, needle: &str) -> bool {
        self.side_data_list
            .iter()
            .filter_map(|s| s.side_data_type.as_deref())
            .any(|t| t.to_ascii_lowercase().contains(needle))
    }

    pub fn bit_depth(&self) -> Option<u32> {
        let raw = self
            .bits_per_raw_sample
            .filter(|b| *b > 0.0)
            .map(|b| b as u32);
        let sample = self.bits_per_sample.filter(|b| *b > 0);
        raw.or(sample)
            .or_else(|| self.pix_fmt.as_deref().and_then(depth_from_pix_fmt))
    }
}

/// `30000/1001` -> 29.97. Rejects `0/0`.
pub fn parse_rate(r: &str) -> Option<f64> {
    let (n, d) = r.split_once('/')?;
    let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
    (d != 0.0 && n > 0.0).then(|| n / d)
}

fn depth_from_pix_fmt(p: &str) -> Option<u32> {
    const EIGHT: [&str; 14] = [
        "yuv410p", "yuv411p", "yuv420p", "yuv422p", "yuv444p", "yuvj420p", "yuvj422p", "yuvj444p",
        "nv12", "nv21", "yuva420p", "rgb24", "bgr24", "gray",
    ];
    if p.contains("p16") {
        Some(16)
    } else if p.contains("p12") || p.contains("p012") {
        Some(12)
    } else if p.contains("p10") || p.contains("p010") {
        Some(10)
    } else {
        EIGHT.contains(&p).then_some(8)
    }
}
