//! Rounded panels and tree summaries.

use console::{measure_text_width, Term};

use super::{accent, muted, truncate_middle};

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
