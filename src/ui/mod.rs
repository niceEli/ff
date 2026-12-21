//! Terminal output: colors, number formatting, panels, trees and progress bars.

mod bars;
mod fmt;
mod panel;

use std::env;
use std::fmt::Display;
use std::io::IsTerminal;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use console::{style, StyledObject};

pub use bars::{bar, spinner};
pub use fmt::{
    fmt_bitrate, fmt_clock, fmt_duration, fmt_elapsed, fmt_fps, fmt_size, fmt_speed,
    truncate_middle,
};
pub use panel::{print_box, print_tree, TreeItem};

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
