//! The header panel before a job and the tree after it.

use std::path::Path;

use crate::ui::{self, TreeItem};

pub fn print_header(label: &str, input: &Path, output: &Path, input_size: Option<u64>) {
    let mut in_value = input.display().to_string();
    if let Some(size) = input_size {
        in_value.push_str(&format!("  ·  {}", ui::fmt_size(size)));
    }
    let rows = [
        ("input", in_value),
        ("output", output.display().to_string()),
    ];
    ui::print_box(&format!("ff {label}"), &rows);
}

pub struct Summary<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub input_size: Option<u64>,
    pub output_size: Option<u64>,
    pub processed: Option<f64>,
    pub elapsed: f64,
    pub speed: Option<f64>,
}

pub fn print_summary(s: &Summary) {
    println!();
    let key = |k: &str| ui::muted(format!("{k:<8}")).to_string();
    let dot = ui::muted("·");
    let mut items = Vec::new();

    let mut in_text = format!("{}{}", key("input"), ui::accent(s.input.display()));
    if let Some(size) = s.input_size {
        in_text.push_str(&format!("  {dot} {}", ui::muted(ui::fmt_size(size))));
    }
    items.push(TreeItem::new(in_text));

    let mut out_text = format!("{}{}", key("output"), ui::accent(s.output.display()));
    if let Some(size) = s.output_size {
        out_text.push_str(&format!("  {dot} {}", ui::strong(ui::fmt_size(size))));
        if let Some(in_size) = s.input_size.filter(|n| *n > 0) {
            let ratio = (size as f64 - in_size as f64) / in_size as f64 * 100.0;
            if ratio <= -0.05 {
                out_text.push_str(&format!(
                    "  {dot} {}",
                    ui::good(format!("↓ {:.1}%", -ratio))
                ));
            } else if ratio >= 0.05 {
                out_text.push_str(&format!("  {dot} {}", ui::warn(format!("↑ {ratio:.1}%"))));
            }
        }
    }
    items.push(TreeItem::new(out_text));

    let mut media_parts = Vec::new();
    if let Some(secs) = s.processed.filter(|p| p.is_finite() && *p > 0.0) {
        media_parts.push(ui::strong(ui::fmt_clock(secs)).to_string());
    }
    if let Some(x) = s.speed.filter(|x| x.is_finite() && *x > 0.0) {
        media_parts.push(ui::accent(ui::fmt_speed(x)).to_string());
    }
    if !media_parts.is_empty() {
        items.push(TreeItem::new(format!(
            "{}{}",
            key("media"),
            media_parts.join(&ui::muted("  ·  ").to_string())
        )));
    }

    let root = format!(
        "{} {} {}",
        ui::good("✔"),
        ui::strong("Done"),
        ui::muted(format!("in {}", ui::fmt_elapsed(s.elapsed)))
    );
    ui::print_tree(&root, &items);
}
