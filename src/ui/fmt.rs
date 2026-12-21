//! Number and text formatting shared by every command.

use console::measure_text_width;

pub fn fmt_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1000.0 && unit < UNITS.len() - 1 {
        v /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", UNITS[unit])
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

/// `0:42` or `1:02:03`.
pub fn fmt_clock(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `00:01:30.50` (for media metadata).
pub fn fmt_duration(secs: f64) -> String {
    let ms = (secs.max(0.0) * 1000.0).round() as u64;
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let s = (ms % 60_000) as f64 / 1000.0;
    format!("{h:02}:{m:02}:{s:05.2}")
}

pub fn fmt_elapsed(secs: f64) -> String {
    if secs < 0.1 {
        format!("{secs:.2}s")
    } else if secs < 60.0 {
        format!("{secs:.1}s")
    } else if secs < 3600.0 {
        format!("{}m {:02}s", (secs / 60.0) as u64, (secs % 60.0) as u64)
    } else {
        format!(
            "{}h {:02}m",
            (secs / 3600.0) as u64,
            ((secs % 3600.0) / 60.0) as u64
        )
    }
}

pub fn fmt_speed(speed: f64) -> String {
    if speed >= 100.0 {
        format!("{speed:.0}x")
    } else if speed >= 10.0 {
        format!("{speed:.1}x")
    } else {
        format!("{speed:.2}x")
    }
}

pub fn fmt_bitrate(bps: f64) -> String {
    if bps >= 1_000_000.0 {
        format!("{:.2} Mb/s", bps / 1_000_000.0)
    } else {
        format!("{:.0} kb/s", bps / 1_000.0)
    }
}

/// `30`, `23.976`, `59.94`: up to three decimals, no trailing zeros.
pub fn fmt_fps(fps: f64) -> String {
    let s = format!("{fps:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

pub fn truncate_middle(s: &str, max: usize) -> String {
    if measure_text_width(s) <= max {
        return s.to_owned();
    }
    if max <= 1 {
        return "…".into();
    }
    let keep = max - 1;
    let left_budget = keep / 2;
    let right_budget = keep - left_budget;

    let mut left = String::new();
    let mut left_w = 0;
    for c in s.chars() {
        let w = measure_text_width(c.encode_utf8(&mut [0u8; 4]));
        if left_w + w > left_budget {
            break;
        }
        left.push(c);
        left_w += w;
    }

    let mut right_chars = Vec::new();
    let mut right_w = 0;
    for c in s.chars().rev() {
        let w = measure_text_width(c.encode_utf8(&mut [0u8; 4]));
        if right_w + w > right_budget {
            break;
        }
        right_chars.push(c);
        right_w += w;
    }
    right_chars.reverse();
    let right: String = right_chars.into_iter().collect();
    format!("{left}…{right}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(999), "999 B");
        assert_eq!(fmt_size(1_500), "1.5 KB");
        assert_eq!(fmt_size(583_978), "584 KB");
        assert_eq!(fmt_size(2_500_000_000), "2.5 GB");
    }

    #[test]
    fn clocks() {
        assert_eq!(fmt_clock(42.9), "0:42");
        assert_eq!(fmt_clock(3723.0), "1:02:03");
        assert_eq!(fmt_duration(90.5), "00:01:30.50");
        assert_eq!(fmt_duration(5.061), "00:00:05.06");
    }

    #[test]
    fn rates() {
        assert_eq!(fmt_fps(30.0), "30");
        assert_eq!(fmt_fps(24000.0 / 1001.0), "23.976");
        assert_eq!(fmt_fps(59.94), "59.94");
        assert_eq!(fmt_bitrate(923_102.0), "923 kb/s");
        assert_eq!(fmt_bitrate(4_500_000.0), "4.50 Mb/s");
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate_middle("short", 10), "short");
        let t = truncate_middle("abcdefghijklmnop", 9);
        assert_eq!(measure_text_width(&t), 9);
        assert!(t.contains('…'));
    }
}
