//! One ffmpeg invocation: `ffmpeg <pre> -i <input> <post> <output>`.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use super::progress::{run_plain, run_progress, Outcome};
use super::summary::{print_header, print_summary, Summary};
use super::util::{display, expected_duration, probe_duration};
use super::{Ctx, RunError};
use crate::ui;

pub struct Job {
    input: PathBuf,
    output: PathBuf,
    pre: Vec<OsString>,
    post: Vec<OsString>,
    label: &'static str,
    spinner_only: bool,
}

impl Job {
    pub fn new(input: impl Into<PathBuf>, output: impl Into<PathBuf>) -> Self {
        Self {
            input: input.into(),
            output: output.into(),
            pre: Vec::new(),
            post: Vec::new(),
            label: "processing",
            spinner_only: false,
        }
    }

    /// Args that go before `-i` (input options like `-ss`).
    pub fn pre<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.pre
            .extend(args.into_iter().map(|a| a.as_ref().to_owned()));
        self
    }

    /// Args that go after `-i` (codecs, filters, etc).
    pub fn post<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.post
            .extend(args.into_iter().map(|a| a.as_ref().to_owned()));
        self
    }

    pub fn label(mut self, label: &'static str) -> Self {
        self.label = label;
        self
    }

    /// Use a spinner instead of a progress bar (for jobs with no meaningful duration).
    pub fn spinner(mut self) -> Self {
        self.spinner_only = true;
        self
    }

    fn check(&self, ctx: &Ctx) -> Result<(), RunError> {
        if self.input == self.output {
            return Err(RunError::SameFile(self.input.clone()));
        }
        if ctx.flags.dry_run {
            return Ok(());
        }
        if !self.input.exists() {
            return Err(RunError::MissingInput(self.input.clone()));
        }
        if !self.input.is_file() && !is_device(&self.input) {
            return Err(RunError::NotAFile(self.input.clone()));
        }
        if self.output.exists() && !ctx.flags.force {
            return Err(RunError::OutputExists(self.output.clone()));
        }
        Ok(())
    }

    fn command(&self, ctx: &Ctx) -> Command {
        let g = ctx.flags;
        let mut cmd = Command::new(&ctx.ffmpeg);
        cmd.arg("-hide_banner");
        // a dry run prints a command you can paste, so skip our progress plumbing
        if !g.dry_run {
            if g.verbose {
                cmd.args(["-loglevel", "info", "-stats"]);
            } else {
                cmd.args(["-loglevel", "warning", "-nostats", "-progress", "pipe:1"]);
            }
        }
        // we've already checked for clobbering, so -n is just a second safety net
        cmd.arg(if g.force { "-y" } else { "-n" });
        cmd.args(&self.pre)
            .arg("-i")
            .arg(&self.input)
            .args(&self.post)
            .arg(&self.output);
        cmd
    }

    pub fn run(self, ctx: &Ctx) -> Result<(), RunError> {
        self.check(ctx)?;
        let mut cmd = self.command(ctx);

        if ctx.flags.dry_run {
            println!("{}", display(&cmd));
            return Ok(());
        }

        if let Some(dir) = self.output.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|source| RunError::CreateDir {
                path: dir.to_owned(),
                source,
            })?;
        }

        let input_size = std::fs::metadata(&self.input).ok().map(|m| m.len());
        let total = if self.spinner_only {
            None
        } else {
            probe_duration(&ctx.ffprobe, &self.input).and_then(|d| expected_duration(&self.pre, d))
        };

        print_header(self.label, &self.input, &self.output, input_size);
        let _ = std::io::stdout().flush();

        let started = Instant::now();
        let result = if ctx.flags.verbose {
            run_plain(&mut cmd, ctx)
        } else {
            run_progress(&mut cmd, ctx, self.label, total, !self.spinner_only)
        };
        let outcome = match result {
            Ok(o) => o,
            Err(e) => {
                self.discard_partial_output();
                return Err(e);
            }
        };
        let elapsed = started.elapsed().as_secs_f64();

        let (processed, speed) = self.stats(&outcome, total, elapsed);
        print_summary(&Summary {
            input: &self.input,
            output: &self.output,
            input_size,
            output_size: std::fs::metadata(&self.output).ok().map(|m| m.len()),
            processed,
            elapsed,
            speed,
        });
        Ok(())
    }

    fn stats(&self, o: &Outcome, total: Option<f64>, elapsed: f64) -> (Option<f64>, Option<f64>) {
        if self.spinner_only {
            return (None, None);
        }
        let speed = o.speed.or_else(|| match total {
            Some(t) if t > 0.0 && elapsed > 0.0 => Some(t / elapsed),
            _ => None,
        });
        (total.or(o.processed), speed)
    }

    /// A failed run leaves a truncated file behind; don't make the user clean it up.
    fn discard_partial_output(&self) {
        if self.output.is_file() && std::fs::remove_file(&self.output).is_ok() {
            eprintln!(
                "  {}",
                ui::muted(format!(
                    "removed incomplete output {}",
                    self.output.display()
                ))
            );
        }
    }
}

/// `/dev/stdin` and friends exist but aren't regular files.
fn is_device(path: &std::path::Path) -> bool {
    path.starts_with("/dev")
}
