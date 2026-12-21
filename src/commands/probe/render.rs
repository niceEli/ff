//! Prints a probe: summary panel, stream tree, metadata and chapters.

use std::path::Path;

use super::model::{Chapter, Kind, Media, Stream};
use super::rows::{chapter_label, container_rows, metadata_rows, stream_rows};
use crate::ui::{self, TreeItem};

/// How many chapters to list before folding the rest behind `--all`.
const CHAPTER_PREVIEW: usize = 8;

pub fn print(path: &Path, m: &Media, all: bool) {
    ui::print_box(&path.display().to_string(), &container_rows(m));

    section("streams", stream_items(m, all));
    section("metadata", metadata_items(m, all));
    section("chapters", chapter_items(&m.chapters, all));
}

fn section(title: &str, items: Vec<TreeItem>) {
    if items.is_empty() {
        return;
    }
    println!();
    ui::print_tree(&ui::accent(title).to_string(), &items);
}

fn field(label: &str, value: impl std::fmt::Display) -> TreeItem {
    TreeItem::new(format!("{} {}", ui::muted(format!("{label:<12}")), value))
}

fn stream_items(m: &Media, all: bool) -> Vec<TreeItem> {
    let (attachments, shown): (Vec<&Stream>, Vec<&Stream>) = m
        .streams
        .iter()
        .partition(|s| s.kind() == Kind::Attachment && !all);

    let mut items: Vec<TreeItem> = shown.into_iter().map(|s| stream_item(s, all)).collect();
    if !attachments.is_empty() {
        items.push(TreeItem::new(format!(
            "{}  {}",
            ui::accent("attachments"),
            ui::muted(format!("{} files (--all to list)", attachments.len()))
        )));
    }
    items
}

fn stream_item(s: &Stream, all: bool) -> TreeItem {
    let mut item = TreeItem::new(headline(s));
    for (label, value) in stream_rows(s, all) {
        item.children.push(field(label, ui::strong(value)));
    }
    if all {
        for (key, value) in s.tags.sorted() {
            if is_shown_in_headline(key) {
                continue;
            }
            item.children.push(field(
                &key.to_ascii_lowercase(),
                ui::muted(one_line(value, 120)),
            ));
        }
    }
    item
}

/// `#1 audio · aac · jpn "Commentary" [default]`
fn headline(s: &Stream) -> String {
    let kind = match s.kind() {
        Kind::Other => s.codec_type.as_deref().unwrap_or("unknown"),
        _ => s.codec_type.as_deref().unwrap_or("?"),
    };
    let codec = if s.kind() == Kind::Attachment {
        s.tags
            .get("filename")
            .or(s.codec_name.as_deref())
            .unwrap_or("?")
    } else {
        s.codec_name.as_deref().unwrap_or("?")
    };
    let mut text = format!(
        "{} {} {} {}",
        ui::muted(format!("#{}", s.index)),
        ui::accent(kind),
        ui::muted("·"),
        ui::strong(codec)
    );
    if let Some(lang) = s.language() {
        text.push_str(&format!("  {}", ui::muted(lang)));
    }
    if let Some(title) = s.title() {
        text.push_str(&format!(
            "  {}",
            ui::muted(format!("\"{}\"", one_line(title, 60)))
        ));
    }
    for flag in s.flags() {
        text.push_str(&format!(" {}", ui::warn(format!("[{flag}]"))));
    }
    text
}

fn is_shown_in_headline(key: &str) -> bool {
    ["language", "title"]
        .iter()
        .any(|k| key.eq_ignore_ascii_case(k))
}

fn metadata_items(m: &Media, all: bool) -> Vec<TreeItem> {
    metadata_rows(&m.format, all)
        .into_iter()
        .map(|(k, v)| field(&ui::truncate_middle(&k, 12), ui::strong(one_line(&v, 100))))
        .collect()
}

fn chapter_items(chapters: &[Chapter], all: bool) -> Vec<TreeItem> {
    let limit = if all { chapters.len() } else { CHAPTER_PREVIEW };
    let mut items: Vec<TreeItem> = chapters
        .iter()
        .enumerate()
        .take(limit)
        .map(|(i, c)| {
            let at = ui::fmt_clock(c.start_time.unwrap_or(0.0));
            TreeItem::new(format!(
                "{} {:>7}  {}",
                ui::muted(format!("{:>2}", i + 1)),
                ui::accent(at),
                chapter_label(c)
            ))
        })
        .collect();
    if chapters.len() > limit {
        items.push(TreeItem::new(
            ui::muted(format!("… {} more (--all to list)", chapters.len() - limit)).to_string(),
        ));
    }
    items
}

/// Collapse newlines and cap the length so one chatty tag can't wreck the layout.
fn one_line(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    ui::truncate_middle(&flat, max)
}
