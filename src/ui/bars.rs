//! Spinners and progress bars (drawn on stderr, hidden when it isn't a TTY).

use std::time::Duration;

use indicatif::{ProgressBar, ProgressStyle};

const TICKS: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏ ";

pub fn spinner() -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("  {spinner:.cyan} {msg:<24} {elapsed_precise}")
            .expect("valid spinner template")
            .tick_chars(TICKS),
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
        .tick_chars(TICKS)
        .progress_chars("█▉▊▋▌▍▎▏░"),
    );
    pb.enable_steady_tick(Duration::from_millis(80));
    pb
}
