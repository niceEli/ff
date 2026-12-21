//! Running ffmpeg and turning its `-progress` stream into a bar.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use super::util::{name, spawn_error};
use super::{Ctx, RunError};
use crate::ui;

/// What we learned while ffmpeg ran.
pub struct Outcome {
    pub processed: Option<f64>,
    pub speed: Option<f64>,
}

/// `-verbose`: let ffmpeg write straight to the terminal.
pub fn run_plain(cmd: &mut Command, ctx: &Ctx) -> Result<Outcome, RunError> {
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

pub fn run_progress(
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
                    let clock = ui::fmt_clock(cur_time);
                    let msg = match cur_speed {
                        Some(s) => format!("{label}  {clock}  {}", ui::fmt_speed(s)),
                        None => format!("{label}  {clock}"),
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
