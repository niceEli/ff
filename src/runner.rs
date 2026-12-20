use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Instant;

use thiserror::Error;

use crate::cli::Global;
use crate::ui::{self, TreeItem};

#[derive(Debug, Error)]
pub enum RunError {
    #[error("couldn't find `{0}`, is it installed? (you can set its path in the config file)")]
    NotFound(String),
    #[error("failed to launch {program}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed while waiting for {program}")]
    Wait {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{program} exited with {status}")]
    Failed { program: String, status: ExitStatus },
    #[error("input file not found: {}", .0.display())]
    MissingInput(PathBuf),
    #[error("output already exists: {} (use --force to overwrite)", .0.display())]
    OutputExists(PathBuf),
    #[error("input and output are the same file: {}", .0.display())]
    SameFile(PathBuf),
}

/// Everything a command needs to run: flags plus resolved tool paths.
pub struct Ctx {
    pub flags: Global,
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

/// One ffmpeg invocation: `ffmpeg <pre> -i <input> <post> <output>`.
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

    pub fn run(self, ctx: &Ctx) -> Result<(), RunError> {
        let g = ctx.flags;
        if self.input == self.output {
            return Err(RunError::SameFile(self.input));
        }
        if !g.dry_run {
            if !self.input.exists() {
                return Err(RunError::MissingInput(self.input));
            }
            if self.output.exists() && !g.force {
                return Err(RunError::OutputExists(self.output));
            }
        }

        let mut cmd = Command::new(&ctx.ffmpeg);
        cmd.arg("-hide_banner").arg("-loglevel");
        if g.verbose {
            cmd.args(["info", "-stats", "-y"]);
        } else {
            cmd.args(["warning", "-nostats", "-progress", "pipe:1", "-y"]);
        }
        cmd.args(&self.pre)
            .arg("-i")
            .arg(&self.input)
            .args(&self.post)
            .arg(&self.output);

        if g.dry_run {
            println!("{}", display(&cmd));
            return Ok(());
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
        let outcome = if g.verbose {
            run_plain(&mut cmd, ctx)?
        } else {
            run_progress(&mut cmd, ctx, self.label, total, !self.spinner_only)?
        };
        let elapsed = started.elapsed().as_secs_f64();
        let output_size = std::fs::metadata(&self.output).ok().map(|m| m.len());

        let (processed, speed) = if self.spinner_only {
            (None, None)
        } else {
            let processed = total.or(outcome.processed);
            let speed = outcome.speed.or_else(|| match total {
                Some(t) if t > 0.0 && elapsed > 0.0 => Some(t / elapsed),
                _ => None,
            });
            (processed, speed)
        };
        print_summary(
            &self.input,
            &self.output,
            input_size,
            output_size,
            processed,
            elapsed,
            speed,
        );
        Ok(())
    }
}

struct Outcome {
    processed: Option<f64>,
    speed: Option<f64>,
}

fn run_plain(cmd: &mut Command, ctx: &Ctx) -> Result<Outcome, RunError> {
    let status = cmd
        .stdin(Stdio::null())
        .status()
        .map_err(|e| spawn_error(&ctx.ffmpeg, e))?;
    if !status.success() {
        return Err(RunError::Failed {
            program: name(&ctx.ffmpeg),
            status,
        });
    }
    Ok(Outcome {
        processed: None,
        speed: None,
    })
}

fn run_progress(
    cmd: &mut Command,
    ctx: &Ctx,
    label: &str,
    total: Option<f64>,
    track_stats: bool,
) -> Result<Outcome, RunError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(&ctx.ffmpeg, e))?;
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");

    let pb = match total {
        Some(secs) if secs > 0.0 => ui::bar((secs * 1000.0).ceil() as u64),
        _ => ui::spinner(),
    };
    pb.set_message(progress_message(label, None));

    let err_pb = pb.clone();
    let stderr_thread = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let line = line.trim_end();
            if line.is_empty() {
                continue;
            }
            err_pb.suspend(|| eprintln!("{}", ui::muted(format!("  {line}"))));
        }
    });

    let mut reader = BufReader::new(stdout);
    let mut buf = String::new();
    let mut cur_time = 0.0_f64;
    let mut cur_speed: Option<f64> = None;
    let mut processed: Option<f64> = None;
    loop {
        buf.clear();
        match reader.read_line(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Some((key, value)) = buf.trim().split_once('=') else {
            continue;
        };
        match key {
            "out_time_us" | "out_time_ms" => {
                if let Ok(us) = value.parse::<i64>() {
                    if us >= 0 {
                        cur_time = us as f64 / 1_000_000.0;
                    }
                }
            }
            "speed" => {
                cur_speed = value.trim().trim_end_matches('x').parse::<f64>().ok();
            }
            "progress" => {
                processed = Some(processed.unwrap_or(0.0).max(cur_time));
                if let Some(total_secs) = total.filter(|t| *t > 0.0) {
                    let pos = (cur_time.min(total_secs) * 1000.0).round() as u64;
                    pb.set_position(pos);
                    pb.set_message(progress_message(label, cur_speed));
                } else if track_stats {
                    let msg = match cur_speed {
                        Some(s) => {
                            format!("{label}  {}  {}", ui::fmt_clock(cur_time), ui::fmt_speed(s))
                        }
                        None => format!("{label}  {}", ui::fmt_clock(cur_time)),
                    };
                    pb.set_message(msg);
                }
            }
            _ => {}
        }
    }

    let status = child.wait().map_err(|e| RunError::Wait {
        program: name(&ctx.ffmpeg),
        source: e,
    })?;
    let _ = stderr_thread.join();
    pb.finish_and_clear();
    if !status.success() {
        return Err(RunError::Failed {
            program: name(&ctx.ffmpeg),
            status,
        });
    }
    Ok(Outcome {
        processed,
        speed: cur_speed,
    })
}

fn progress_message(label: &str, speed: Option<f64>) -> String {
    match speed {
        Some(s) if s.is_finite() && s > 0.0 => format!("{label} {}", ui::fmt_speed(s)),
        _ => label.to_owned(),
    }
}

fn print_header(label: &str, input: &Path, output: &Path, input_size: Option<u64>) {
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

fn print_summary(
    input: &Path,
    output: &Path,
    input_size: Option<u64>,
    output_size: Option<u64>,
    processed: Option<f64>,
    elapsed: f64,
    speed: Option<f64>,
) {
    println!();
    let key = |s: &str| ui::muted(format!("{s:<8}")).to_string();
    let dot = ui::muted("·");
    let mut items = Vec::new();

    let mut in_text = format!("{}{}", key("input"), ui::accent(input.display()));
    if let Some(size) = input_size {
        in_text.push_str(&format!("  {dot} {}", ui::muted(ui::fmt_size(size))));
    }
    items.push(TreeItem::new(in_text));

    let mut out_text = format!("{}{}", key("output"), ui::accent(output.display()));
    if let Some(size) = output_size {
        out_text.push_str(&format!("  {dot} {}", ui::strong(ui::fmt_size(size))));
        if let Some(in_size) = input_size.filter(|s| *s > 0) {
            let ratio = (size as f64 - in_size as f64) / in_size as f64 * 100.0;
            if ratio <= -0.05 {
                out_text.push_str(&format!(
                    "  {dot} {}",
                    ui::good(format!("↓ {:.1}%", -ratio))
                ));
            } else if ratio >= 0.05 {
                out_text.push_str(&format!("  {dot} {}", ui::warn(format!("↑ {:.1}%", ratio))));
            }
        }
    }
    items.push(TreeItem::new(out_text));

    let mut media_parts = Vec::new();
    if let Some(secs) = processed.filter(|p| p.is_finite() && *p > 0.0) {
        media_parts.push(ui::strong(ui::fmt_clock(secs)).to_string());
    }
    if let Some(s) = speed.filter(|s| s.is_finite() && *s > 0.0) {
        media_parts.push(ui::accent(ui::fmt_speed(s)).to_string());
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
        ui::muted(format!("in {}", ui::fmt_elapsed(elapsed)))
    );
    ui::print_tree(&root, &items);
}

fn probe_duration(ffprobe: &Path, input: &Path) -> Option<f64> {
    let out = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(input)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let secs = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()?;
    (secs.is_finite() && secs > 0.0).then_some(secs)
}

/// Work out how long the output should be from the input duration and `-ss`/`-to`/`-t`.
fn expected_duration(pre: &[OsString], input_dur: f64) -> Option<f64> {
    let mut start = 0.0;
    let mut to = None;
    let mut len = None;
    let mut i = 0;
    while i < pre.len() {
        let arg = pre[i].to_string_lossy();
        match arg.as_ref() {
            "-ss" => {
                if let Some(v) = pre
                    .get(i + 1)
                    .and_then(|v| parse_time(&v.to_string_lossy()))
                {
                    start = v;
                    i += 1;
                }
            }
            "-to" => {
                to = pre
                    .get(i + 1)
                    .and_then(|v| parse_time(&v.to_string_lossy()));
                i += 1;
            }
            "-t" => {
                len = pre
                    .get(i + 1)
                    .and_then(|v| parse_time(&v.to_string_lossy()));
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let dur = match (len, to) {
        (Some(t), _) => t,
        (None, Some(end)) => end - start,
        (None, None) => input_dur - start,
    };
    (dur.is_finite() && dur > 0.0).then_some(dur)
}

/// Parse `90`, `1:30`, or `00:01:30.5`.
fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let negative = s.starts_with('-');
    let body = s.strip_prefix('-').unwrap_or(s);
    let parts = body.split(':');
    let mut values = Vec::new();
    for part in parts {
        values.push(part.parse::<f64>().ok()?);
    }
    if values.is_empty() || values.len() > 3 {
        return None;
    }
    let mut total = 0.0;
    for v in values {
        total = total * 60.0 + v;
    }
    Some(if negative { -total } else { total })
}

/// Run a program and capture its stdout.
pub fn capture<I, S>(program: &Path, args: I) -> Result<String, RunError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| spawn_error(program, e))?;
    if !out.status.success() {
        eprint!("{}", String::from_utf8_lossy(&out.stderr));
        return Err(RunError::Failed {
            program: name(program),
            status: out.status,
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `<dir>/<stem>.<tag>.<ext>`, keeping the input's extension unless one is given.
pub fn derived_output(input: &Path, tag: &str, ext: Option<&str>) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".into());
    let ext = ext
        .map(str::to_owned)
        .or_else(|| input.extension().map(|e| e.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "mp4".into());
    input.with_file_name(format!("{stem}.{tag}.{ext}"))
}

fn name(program: &Path) -> String {
    program.display().to_string()
}

fn spawn_error(program: &Path, source: std::io::Error) -> RunError {
    if source.kind() == std::io::ErrorKind::NotFound {
        RunError::NotFound(name(program))
    } else {
        RunError::Spawn {
            program: name(program),
            source,
        }
    }
}

fn display(cmd: &Command) -> String {
    std::iter::once(cmd.get_program())
        .chain(cmd.get_args())
        .map(|a| quote(&a.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(s: &str) -> String {
    let safe = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=,+@%".contains(c));
    if safe {
        s.to_owned()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}
