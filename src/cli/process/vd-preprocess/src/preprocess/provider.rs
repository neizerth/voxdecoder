//! Media providers (DSP / media backends).

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use super::ffmpeg_args::ffmpeg_args;
use super::filter::FilterSpec;
use super::PreprocessError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaProviderSpec {
    pub name: String,
}

pub trait MediaProvider {
    #[allow(dead_code)]
    fn name(&self) -> &'static str;
    fn apply(
        &self,
        filter: &FilterSpec,
        input: &Path,
        output: &Path,
    ) -> Result<(), PreprocessError>;
}

pub fn resolve_provider(name: &str) -> Result<Box<dyn MediaProvider>, PreprocessError> {
    match name {
        "stub" => Ok(Box::new(StubProvider)),
        "ffmpeg" => Ok(Box::new(FfmpegProvider)),
        "sox" | "deepfilternet" | "rnnoise" | "demucs" => Err(PreprocessError::Unavailable(
            format!("provider '{name}' is not wired in this build; use stub or ffmpeg"),
        )),
        other => Err(PreprocessError::Usage(format!(
            "unknown media provider: {other}"
        ))),
    }
}

/// Plan-time check: stub always ok; ffmpeg ok if binary exists (or plan with argv only).
pub fn provider_available_for_plan(name: &str) -> Result<(), PreprocessError> {
    match name {
        "stub" => Ok(()),
        "ffmpeg" => {
            let _ = find_ffmpeg()?;
            Ok(())
        }
        "sox" | "deepfilternet" | "rnnoise" | "demucs" => Err(PreprocessError::Unavailable(
            format!("provider '{name}' is not wired in this build"),
        )),
        other => Err(PreprocessError::Usage(format!(
            "unknown media provider: {other}"
        ))),
    }
}

fn find_ffmpeg() -> Result<PathBuf, PreprocessError> {
    if let Ok(p) = std::env::var("VD_FFMPEG") {
        let path = PathBuf::from(p);
        if path.exists() {
            return Ok(path);
        }
    }
    which("ffmpeg").ok_or_else(|| {
        PreprocessError::Unavailable(
            "ffmpeg not found on PATH (set VD_FFMPEG or use --provider stub)".into(),
        )
    })
}

/// Best-effort ffmpeg path for duration probing (may be missing).
pub fn find_ffmpeg_for_probe() -> Option<PathBuf> {
    find_ffmpeg().ok()
}

fn which(bin: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{bin}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
        None
    })
}

struct StubProvider;

impl MediaProvider for StubProvider {
    fn name(&self) -> &'static str {
        "stub"
    }

    fn apply(
        &self,
        filter: &FilterSpec,
        input: &Path,
        output: &Path,
    ) -> Result<(), PreprocessError> {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|e| PreprocessError::Other(e.to_string()))?;
        }
        // Copy bytes; annotate with a tiny sidecar marker in extended attrs? Keep simple: copy.
        fs::copy(input, output).map_err(|e| {
            PreprocessError::Other(format!(
                "stub {} {}→{}: {e}",
                filter.operation,
                input.display(),
                output.display()
            ))
        })?;
        Ok(())
    }
}

struct FfmpegProvider;

impl MediaProvider for FfmpegProvider {
    fn name(&self) -> &'static str {
        "ffmpeg"
    }

    fn apply(
        &self,
        filter: &FilterSpec,
        input: &Path,
        output: &Path,
    ) -> Result<(), PreprocessError> {
        apply_ffmpeg(filter, input, output, None, None)
    }
}

/// Run one ffmpeg filter step, optionally reporting local 0–100 progress via `-progress pipe:1`.
pub fn apply_ffmpeg(
    filter: &FilterSpec,
    input: &Path,
    output: &Path,
    duration_sec: Option<f64>,
    on_progress: Option<&dyn Fn(u8)>,
) -> Result<(), PreprocessError> {
    let bin = find_ffmpeg()?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| PreprocessError::Other(e.to_string()))?;
    }
    let mut args = ffmpeg_args(filter, input, output)?;
    // After `-y`: quiet stats + machine-readable progress on stdout.
    args.insert(1, "-nostats".into());
    args.insert(2, "-loglevel".into());
    args.insert(3, "error".into());
    args.insert(4, "-progress".into());
    args.insert(5, "pipe:1".into());

    let mut child = Command::new(&bin)
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| PreprocessError::Other(format!("ffmpeg spawn: {e}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| PreprocessError::Other("ffmpeg stdout missing".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| PreprocessError::Other("ffmpeg stderr missing".into()))?;

    // Drain stderr concurrently so a noisy failure cannot deadlock the pipe.
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut buf);
        buf
    });

    let mut last_pct = 0u8;
    if let Some(cb) = on_progress {
        cb(0);
    }
    let reader = BufReader::new(stdout);
    for line in reader.lines() {
        let Ok(line) = line else {
            break;
        };
        if let Some(ms) = line.strip_prefix("out_time_ms=") {
            if let (Some(dur), Ok(ms)) = (duration_sec, ms.trim().parse::<f64>()) {
                if dur > 0.0 {
                    let pct = ((ms / 1000.0 / dur) * 100.0).clamp(0.0, 99.0) as u8;
                    if pct != last_pct {
                        last_pct = pct;
                        if let Some(cb) = on_progress {
                            cb(pct);
                        }
                    }
                }
            }
        } else if line.trim() == "progress=end" {
            if let Some(cb) = on_progress {
                cb(100);
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| PreprocessError::Other(format!("ffmpeg wait: {e}")))?;
    let err_tail = stderr_handle.join().unwrap_or_default();
    if !status.success() {
        let detail = compact_tool_output(&err_tail);
        return Err(PreprocessError::Other(if detail.is_empty() {
            format!(
                "ffmpeg failed ({status}) for operation {}",
                filter.operation
            )
        } else {
            format!(
                "ffmpeg failed ({status}) for operation {}: {detail}",
                filter.operation
            )
        }));
    }
    if let Some(cb) = on_progress {
        cb(100);
    }
    Ok(())
}

/// Keep a short, MCP-safe snippet: drop ffmpeg progress spam, prefer trailing lines.
pub fn compact_tool_output(raw: &str) -> String {
    const MAX: usize = 1200;
    let cleaned = raw.replace('\r', "\n");
    let mut lines: Vec<&str> = cleaned
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with("ffmpeg version")
                && !l.starts_with("built with")
                && !l.starts_with("configuration:")
                && !l.starts_with("libav")
                && !l.starts_with("libsw")
                && !l.starts_with("size=")
                && !l.starts_with("frame=")
                && !l.starts_with("Press [")
                && !l.starts_with("Stream mapping:")
                && !l.starts_with("Output #")
                && !l.starts_with("Input #")
                && !l.starts_with("  Stream #")
                && !l.starts_with("  Metadata:")
                && !l.starts_with("    ")
        })
        .collect();
    // Keep the last few meaningful lines (real errors live at the end).
    if lines.len() > 12 {
        lines = lines.split_off(lines.len() - 12);
    }
    let joined = lines.join("\n");
    if joined.len() <= MAX {
        return joined;
    }
    let start = joined.len().saturating_sub(MAX);
    let clipped = &joined[start..];
    format!("…{}", clipped.trim_start())
}

pub fn ffmpeg_argv_for_plan(
    filter: &FilterSpec,
    input: &Path,
    output: &Path,
) -> Result<Vec<String>, PreprocessError> {
    ffmpeg_args(filter, input, output)
}

/// Describe planned argv without requiring binary (dry-run when ffmpeg absent still useful for stub).
pub fn describe_step(
    filter: &FilterSpec,
    input: &Path,
    output: &Path,
) -> BTreeMap<String, serde_json::Value> {
    let mut m = BTreeMap::new();
    m.insert("provider".into(), serde_json::json!(filter.provider));
    m.insert("operation".into(), serde_json::json!(filter.operation));
    m.insert(
        "input".into(),
        serde_json::json!(input.display().to_string()),
    );
    m.insert(
        "output".into(),
        serde_json::json!(output.display().to_string()),
    );
    if !filter.params.is_empty() {
        m.insert(
            "params".into(),
            serde_json::Value::Object(filter.params.clone().into_iter().collect()),
        );
    }
    if filter.provider == "ffmpeg" {
        if let Ok(argv) = ffmpeg_argv_for_plan(filter, input, output) {
            m.insert("argv".into(), serde_json::json!(argv));
        }
    }
    m
}

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
