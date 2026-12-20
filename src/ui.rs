use std::env;
use std::fmt::Display;
use std::io::IsTerminal;
use std::time::Duration;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use console::{measure_text_width, style, StyledObject, Term};
use indicatif::{ProgressBar, ProgressStyle};

/// Work out once whether stdout/stderr get colors, honoring the usual env vars.
pub fn init() {
    let force = env_nonzero("CLICOLOR_FORCE");
    let no_color = env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let dumb = env::var("TERM").is_ok_and(|t| t == "dumb");
    let clicolor = env::var("CLICOLOR").map_or(true, |v| v != "0");

    let enabled = |tty: bool| {
        if force {
            true
        } else if no_color || dumb || !clicolor {
            false
        } else {
            tty
        }
    };
    console::set_colors_enabled(enabled(std::io::stdout().is_terminal()));
    console::set_colors_enabled_stderr(enabled(std::io::stderr().is_terminal()));
}

fn env_nonzero(key: &str) -> bool {
    env::var(key).is_ok_and(|v| !v.is_empty() && v != "0")
}

pub fn accent<D: Display>(d: D) -> StyledObject<D> {
    style(d).cyan().bold()
}

pub fn strong<D: Display>(d: D) -> StyledObject<D> {
    style(d).bold()
}

pub fn good<D: Display>(d: D) -> StyledObject<D> {
    style(d).green().bold()
}

pub fn warn<D: Display>(d: D) -> StyledObject<D> {
    style(d).yellow().bold()
}

pub fn bad<D: Display>(d: D) -> StyledObject<D> {
    style(d).red().bold()
}

pub fn muted<D: Display>(d: D) -> StyledObject<D> {
    style(d).color256(244)
}

pub fn clap_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
        .usage(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
        .literal(AnsiColor::Magenta.on_default().effects(Effects::BOLD))
        .placeholder(AnsiColor::Cyan.on_default())
        .error(AnsiColor::Red.on_default().effects(Effects::BOLD))
        .valid(AnsiColor::Green.on_default())
        .invalid(AnsiColor::Yellow.on_default())
}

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

/// `00:01:30.5` (for media metadata).
pub fn fmt_duration(secs: f64) -> String {
    let secs = secs.max(0.0);
    let h = (secs / 3600.0) as u64;
    let m = ((secs % 3600.0) / 60.0) as u64;
    let s = secs % 60.0;
    format!("{h:02}:{m:02}:{s:04.1}")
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

fn terminal_width() -> usize {
    let cols = Term::stdout().size().1 as usize;
    if cols == 0 {
        80
    } else {
        cols
    }
}

/// Draw a rounded panel with `title` and `label  value` rows.
pub fn print_box(title: &str, rows: &[(&str, String)]) {
    let cols = terminal_width();
    let max_inner = cols.saturating_sub(6).max(30);
    let title = truncate_middle(title, max_inner.saturating_sub(2).max(8));
    let title_w = measure_text_width(&title);
    let label_w = rows
        .iter()
        .map(|(l, _)| measure_text_width(l))
        .max()
        .unwrap_or(0);
    let natural = rows
        .iter()
        .map(|(_, v)| label_w + 2 + measure_text_width(v))
        .max()
        .unwrap_or(0);
    let inner = natural.max(title_w + 1).min(max_inner);
    let dashes = inner.saturating_sub(title_w + 1);
    let border = |s: &str| muted(s).to_string();

    println!(
        "  {} {} {}{}",
        border("╭─"),
        accent(&title),
        border(&"─".repeat(dashes)),
        border("╮")
    );
    for (label, value) in rows {
        let avail = inner.saturating_sub(label_w + 2);
        let (val, vw) = if measure_text_width(value) > avail {
            let cut = truncate_middle(value, avail);
            let w = measure_text_width(&cut);
            (cut, w)
        } else {
            (value.clone(), measure_text_width(value))
        };
        let pad = inner.saturating_sub(label_w + 2 + vw);
        println!(
            "  {} {}  {}{} {}",
            border("│"),
            muted(format!("{label:<label_w$}")),
            val,
            " ".repeat(pad),
            border("│")
        );
    }
    println!(
        "  {}{}",
        border("╰"),
        border(&format!("{}╯", "─".repeat(inner + 2)))
    );
}

pub struct TreeItem {
    pub text: String,
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            children: Vec::new(),
        }
    }
}

pub fn print_tree(root: &str, items: &[TreeItem]) {
    println!("  {root}");
    print_children(items, "  ");
}

fn print_children(items: &[TreeItem], prefix: &str) {
    for (i, item) in items.iter().enumerate() {
        let last = i + 1 == items.len();
        let (branch, cont) = if last {
            ("└─", "   ")
        } else {
            ("├─", "│  ")
        };
        println!("{}{} {}", muted(prefix), muted(branch), item.text);
        if !item.children.is_empty() {
            let child_prefix = format!("{prefix}{cont}");
            print_children(&item.children, &child_prefix);
        }
    }
}

pub fn spinner() -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("  {spinner:.cyan} {msg:<24} {elapsed_precise}")
            .expect("valid spinner template")
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ "),
    );
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}

/// A progress bar whose length is in milliseconds.
pub fn bar(total_ms: u64) -> ProgressBar {
    let pb = ProgressBar::new(total_ms.max(1));
    pb.set_style(
        ProgressStyle::with_template(
            "  {spinner:.cyan} {msg:<18} {bar:22.cyan/blue} {percent:>3}% {elapsed_precise} ETA {eta_precise}",
        )
        .expect("valid bar template")
        .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ ")
        .progress_chars("█▉▊▋▌▍▎▏░"),
    );
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}
