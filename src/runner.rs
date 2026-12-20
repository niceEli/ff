use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use thiserror::Error;

use crate::cli::Global;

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
    #[error("{program} exited with {status}")]
    Failed {
        program: String,
        status: ExitStatus,
    },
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
}

impl Job {
    pub fn new(input: impl Into<PathBuf>, output: impl Into<PathBuf>) -> Self {
        Self {
            input: input.into(),
            output: output.into(),
            pre: Vec::new(),
            post: Vec::new(),
        }
    }

    /// Args that go before `-i` (input options like `-ss`).
    pub fn pre<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.pre.extend(args.into_iter().map(|a| a.as_ref().to_owned()));
        self
    }

    /// Args that go after `-i` (codecs, filters, etc).
    pub fn post<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.post.extend(args.into_iter().map(|a| a.as_ref().to_owned()));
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
        cmd.args(["-hide_banner", "-loglevel"])
            .arg(if g.verbose { "info" } else { "warning" })
            .args(["-stats", "-y"])
            .args(&self.pre)
            .arg("-i")
            .arg(&self.input)
            .args(&self.post)
            .arg(&self.output);

        if g.dry_run {
            println!("{}", display(&cmd));
            return Ok(());
        }

        let status = cmd
            .stdin(Stdio::null())
            .status()
            .map_err(|e| spawn_error(&ctx.ffmpeg, e))?;
        if !status.success() {
            return Err(RunError::Failed { program: name(&ctx.ffmpeg), status });
        }
        println!("-> {}", self.output.display());
        Ok(())
    }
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
