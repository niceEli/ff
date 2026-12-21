//! Small helpers: time parsing, command display, output naming.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::RunError;

/// Parse `90`, `1:30`, or `00:01:30.5` into seconds.
pub fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let negative = s.starts_with('-');
    let body = s.strip_prefix('-').unwrap_or(s);
    let mut values = Vec::new();
    for part in body.split(':') {
        let v = part.parse::<f64>().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        values.push(v);
    }
    if values.len() > 3 {
        return None;
    }
    let total = values.into_iter().fold(0.0, |acc, v| acc * 60.0 + v);
    Some(if negative { -total } else { total })
}

/// Parse a timestamp the user typed, naming the flag in the error.
pub fn check_time(flag: &'static str, value: &str) -> Result<f64, RunError> {
    parse_time(value).ok_or_else(|| RunError::BadTime {
        flag,
        value: value.to_owned(),
    })
}

/// Work out how long the output should be from the input duration and `-ss`/`-to`/`-t`.
pub fn expected_duration(pre: &[OsString], input_dur: f64) -> Option<f64> {
    let mut start = 0.0;
    let mut to = None;
    let mut len = None;
    let mut i = 0;
    while i < pre.len() {
        let value = pre
            .get(i + 1)
            .and_then(|v| parse_time(&v.to_string_lossy()));
        match pre[i].to_string_lossy().as_ref() {
            "-ss" => {
                if let Some(v) = value {
                    start = v;
                    i += 1;
                }
            }
            "-to" => {
                to = value;
                i += 1;
            }
            "-t" => {
                len = value;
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

/// Duration of the container in seconds, if ffprobe can tell.
pub fn probe_duration(ffprobe: &Path, input: &Path) -> Option<f64> {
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

pub fn name(program: &Path) -> String {
    program.display().to_string()
}

pub fn spawn_error(program: &Path, source: std::io::Error) -> RunError {
    if source.kind() == std::io::ErrorKind::NotFound {
        RunError::NotFound(name(program))
    } else {
        RunError::Spawn {
            program: name(program),
            source,
        }
    }
}

/// The command as a copy-pasteable shell line.
pub fn display(cmd: &Command) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time("1:30"), Some(90.0));
        assert_eq!(parse_time("00:01:30.5"), Some(90.5));
        assert_eq!(parse_time("-5"), Some(-5.0));
        assert_eq!(parse_time(""), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time("1:2:3:4"), None);
        assert_eq!(parse_time("1:-30"), None);
    }

    #[test]
    fn durations() {
        assert_eq!(expected_duration(&[], 100.0), Some(100.0));
        assert_eq!(expected_duration(&os(&["-ss", "10"]), 100.0), Some(90.0));
        assert_eq!(
            expected_duration(&os(&["-ss", "10", "-to", "40"]), 100.0),
            Some(30.0)
        );
        assert_eq!(
            expected_duration(&os(&["-ss", "10", "-t", "5"]), 100.0),
            Some(5.0)
        );
        assert_eq!(expected_duration(&os(&["-ss", "200"]), 100.0), None);
    }

    #[test]
    fn output_names() {
        let p = Path::new("/v/clip.mkv");
        assert_eq!(
            derived_output(p, "trim", None),
            Path::new("/v/clip.trim.mkv")
        );
        assert_eq!(
            derived_output(p, "audio", Some("mp3")),
            Path::new("/v/clip.audio.mp3")
        );
        assert_eq!(
            derived_output(Path::new("noext"), "x", None),
            Path::new("noext.x.mp4")
        );
    }

    #[test]
    fn quoting() {
        assert_eq!(quote("plain-file.mp4"), "plain-file.mp4");
        assert_eq!(quote("has space.mp4"), "'has space.mp4'");
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert_eq!(quote(""), "''");
    }
}
