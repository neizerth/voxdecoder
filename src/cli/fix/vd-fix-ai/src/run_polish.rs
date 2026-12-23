//! Chunked generative polish for `vd-fix-ai`.

use std::path::Path;

use crate::chunk::{self, DEFAULT_MAX_CHARS};
use crate::hygiene;
use crate::prompt::{self, Strategy};
use crate::run::{Backend, RunError};
use vd_progress::{Progress, ProgressEvent};

pub(super) struct PolishArgs<'a> {
    pub transcript: &'a str,
    pub strategies: &'a [Strategy],
    pub model: &'a str,
    pub backend: &'a Backend,
    pub glossary: Option<&'a str>,
    pub quiet: bool,
    pub flush_to: Option<&'a Path>,
    pub progress: &'a Progress,
}

pub(super) fn polish_transcript(args: PolishArgs<'_>) -> Result<String, RunError> {
    let PolishArgs {
        transcript,
        strategies,
        model,
        backend,
        glossary,
        quiet,
        flush_to,
        progress,
    } = args;
    let chunks = chunk::chunk_transcript(transcript, DEFAULT_MAX_CHARS);
    let total = chunks.len();
    let mut out = String::with_capacity(transcript.len());

    for (i, piece) in chunks.into_iter().enumerate() {
        let percent = ((i + 1) * 99)
            .checked_div(total)
            .map_or(50, |pct| pct.clamp(1, 99) as u8);
        progress.emit(&ProgressEvent::phase_segment(
            "polishing",
            percent,
            (i + 1) as u32,
            total.max(1) as u32,
        ));
        if !quiet {
            eprintln!(
                "chunk {}/{} ({} chars)…",
                i + 1,
                total,
                piece.chars().count()
            );
        }
        let prompt_text = prompt::build(strategies, &piece, glossary);
        let kept = match backend.generate(model, &prompt_text, piece.chars().count()) {
            Ok(raw) => {
                let candidate = chunk::normalize_model_output(&raw);
                if chunk::accept_chunk(&piece, &candidate) {
                    if !quiet {
                        eprintln!(
                            "chunk {}/{} ok ({} → {} chars)",
                            i + 1,
                            total,
                            piece.chars().count(),
                            candidate.chars().count()
                        );
                    }
                    candidate
                } else {
                    if !quiet {
                        eprintln!(
                            "chunk {}/{} rejected — keeping original ({} chars)",
                            i + 1,
                            total,
                            piece.chars().count()
                        );
                    }
                    piece.clone()
                }
            }
            Err(e) => {
                if !quiet {
                    eprintln!("chunk {}/{} error ({e}) — keeping original", i + 1, total);
                }
                piece.clone()
            }
        };
        let polished = hygiene::apply(&kept);
        out.push_str(&polished);
        if !polished.ends_with('\n') && piece.ends_with('\n') {
            out.push('\n');
        }
        if let Some(path) = flush_to {
            std::fs::write(path, &out).map_err(|e| RunError::Io(path.to_path_buf(), e))?;
        }
    }

    Ok(out)
}
