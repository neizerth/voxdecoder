//! Public inference API: `GigaModel::load` / `.transcribe`.

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use serde::Serialize;

use super::chunk;
use super::config::{GigaLoadOptions, TranscribeOptions};
use super::decoder::ctc;
use super::encoder::conformer::{ConformerConfig, ConformerEncoder, CtcHead};
use super::frontend::mel::{self, MelConfig};
use super::weights::{self, ModelCard, WeightsError};

#[derive(Debug, Clone, Serialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Segment {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Transcript {
    pub text: String,
    pub segments: Vec<Segment>,
    pub words: Option<Vec<Word>>,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error(transparent)]
    Weights(#[from] WeightsError),
    #[error("model load failed: {0}")]
    Load(String),
    #[error("transcription failed: {0}")]
    Transcribe(String),
}

pub struct GigaModel {
    card: ModelCard,
    encoder: ConformerEncoder,
    head: CtcHead,
    device: Device,
    mel: MelConfig,
}

impl GigaModel {
    pub fn load(options: GigaLoadOptions) -> Result<Self, ModelError> {
        let paths = weights::resolve_converted(&options.download_root, &options.model).map_err(
            |e| match e {
                WeightsError::NotFound(p) => ModelError::Load(format!(
                    "converted SafeTensors not found at {} — run vd-gigaam install",
                    p.display()
                )),
                other => ModelError::Weights(other),
            },
        )?;

        let card = ModelCard::load(&paths.card).map_err(ModelError::Load)?;
        if card.decoder != "ctc" {
            return Err(ModelError::Load(format!(
                "decoder '{}' not supported yet (only ctc)",
                card.decoder
            )));
        }

        let device = pick_device(&options)?;
        let weights =
            std::fs::read(&paths.safetensors).map_err(|e| ModelError::Load(e.to_string()))?;
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &device)
            .map_err(|e| ModelError::Load(e.to_string()))?;

        let enc_cfg = ConformerConfig::from_card(&card);
        let encoder = ConformerEncoder::load(vb.pp("encoder"), enc_cfg, &device)
            .map_err(|e| ModelError::Load(e.to_string()))?;
        let head = CtcHead::load(vb.pp("head"), card.head.feat_in, card.head.num_classes)
            .map_err(|e| ModelError::Load(e.to_string()))?;

        let mel = MelConfig {
            sample_rate: card.preprocessor.sample_rate,
            n_mels: card.preprocessor.features,
            n_fft: card.preprocessor.n_fft,
            win_length: card.preprocessor.win_length,
            hop_length: card.preprocessor.hop_length,
            center: card.preprocessor.center,
            f_min: 0.0,
            f_max: None,
        };

        Ok(Self {
            card,
            encoder,
            head,
            device,
            mel,
        })
    }

    /// Extract GigaAM log-mel features (public for golden / layer tests).
    pub fn extract_features(samples: &[f32]) -> mel::MelSpectrogram {
        mel::extract_log_mel(samples, MelConfig::gigaam())
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        opts: TranscribeOptions,
    ) -> Result<Transcript, ModelError> {
        self.transcribe_with_progress(samples, opts, |_, _| {})
    }

    /// Like [`Self::transcribe`], calling `on_chunk(1-based index, total)` after each window.
    pub fn transcribe_with_progress<F>(
        &self,
        samples: &[f32],
        opts: TranscribeOptions,
        mut on_chunk: F,
    ) -> Result<Transcript, ModelError>
    where
        F: FnMut(u32, u32),
    {
        let ranges = chunk::chunk_ranges_with_context(
            samples.len(),
            chunk::MAX_CHUNK_SAMPLES,
            chunk::CONTEXT_SAMPLES,
        );
        if ranges.is_empty() {
            return Ok(Transcript {
                text: String::new(),
                segments: Vec::new(),
                words: None,
            });
        }
        let n = ranges.len() as u32;
        if ranges.len() == 1 {
            let r = ranges[0];
            let out = self.transcribe_window(samples, 0.0, r.core_start, r.core_end, opts)?;
            on_chunk(1, n);
            return Ok(out);
        }

        let sr = f64::from(self.mel.sample_rate);
        let mut texts = Vec::new();
        let mut segments = Vec::new();
        let mut words = if opts.word_timestamps {
            Some(Vec::new())
        } else {
            None
        };

        for (i, r) in ranges.into_iter().enumerate() {
            let offset_sec = r.ctx_start as f64 / sr;
            let part = self.transcribe_window(
                &samples[r.ctx_start..r.ctx_end],
                offset_sec,
                r.core_start,
                r.core_end,
                opts.clone(),
            )?;
            if !part.text.is_empty() {
                texts.push(part.text);
            }
            segments.extend(part.segments);
            if let (Some(acc), Some(w)) = (words.as_mut(), part.words) {
                acc.extend(w);
            }
            // Flush Metal command buffers so pooled temps can be reused between chunks.
            let _ = self.device.synchronize();
            on_chunk((i as u32) + 1, n);
        }

        Ok(Transcript {
            text: texts.join(" "),
            segments,
            words,
        })
    }

    /// Decode `samples` (a context-widened chunk starting at `offset_sec`), then
    /// trim the result down to words falling inside `[core_start, core_end)`
    /// (sample offsets relative to the same axis as `offset_sec`). Each chunk is
    /// authoritative only for its core span — context exists purely to give the
    /// stateless CTC encoder real acoustic material near the cut, not to be emitted.
    fn transcribe_window(
        &self,
        samples: &[f32],
        offset_sec: f64,
        core_start: usize,
        core_end: usize,
        opts: TranscribeOptions,
    ) -> Result<Transcript, ModelError> {
        let features = mel::extract_log_mel(samples, self.mel);
        if features.n_frames == 0 {
            return Ok(Transcript {
                text: String::new(),
                segments: Vec::new(),
                words: None,
            });
        }

        // Mel layout for encoder: [B, T, F]
        let mel_btf = features_to_btf(&features);
        let feat = Tensor::from_vec(
            mel_btf,
            (1, features.n_frames, features.n_mels),
            &self.device,
        )
        .map_err(|e| ModelError::Transcribe(e.to_string()))?;

        let (encoded, enc_len) = self
            .encoder
            .forward(&feat, features.n_frames)
            .map_err(|e| ModelError::Transcribe(e.to_string()))?;

        let log_probs = self
            .head
            .forward(&encoded)
            .map_err(|e| ModelError::Transcribe(e.to_string()))?;

        // [1, T, C] → argmax over C
        let labels = log_probs
            .argmax(candle_core::D::Minus1)
            .map_err(|e| ModelError::Transcribe(e.to_string()))?
            .squeeze(0)
            .map_err(|e| ModelError::Transcribe(e.to_string()))?
            .to_vec1::<u32>()
            .map_err(|e| ModelError::Transcribe(e.to_string()))?;

        let labels = &labels[..enc_len.min(labels.len())];
        let blank = self.card.blank_id();
        let (token_ids, token_frames) = ctc::greedy_collapse_with_frames(labels, blank);

        // sample offsets, relative to this window's start (0 = offset_sec)
        let ctx_start = offset_sec * f64::from(self.mel.sample_rate);
        let core_lo = core_start as f64 - ctx_start;
        let core_hi = core_end as f64 - ctx_start;

        let all_words = frames_to_words(
            &self.card,
            &token_ids,
            &token_frames,
            samples.len(),
            enc_len,
        );
        let sr = f64::from(self.mel.sample_rate);
        let mut all_words = trim_words_to_core(all_words, core_lo, core_hi, sr);
        for w in &mut all_words {
            w.start += offset_sec;
            w.end += offset_sec;
        }

        let text = all_words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        let segments = if text.is_empty() {
            Vec::new()
        } else {
            let start = all_words.first().map(|w| w.start).unwrap_or(offset_sec);
            let end = all_words.last().map(|w| w.end).unwrap_or(offset_sec);
            vec![Segment {
                text: text.clone(),
                start,
                end,
            }]
        };

        let words = if opts.word_timestamps {
            Some(all_words)
        } else {
            None
        };

        Ok(Transcript {
            text,
            segments,
            words,
        })
    }
}

/// Keep only words whose midpoint (in samples, on the window's own time axis)
/// falls inside `[core_lo, core_hi)`. `core_lo`/`core_hi` are sample offsets, not
/// clamped to `[0, len)` — words entirely outside the window's core naturally
/// fail the comparison either way.
fn trim_words_to_core(words: Vec<Word>, core_lo: f64, core_hi: f64, sample_rate: f64) -> Vec<Word> {
    words
        .into_iter()
        .filter(|w| {
            let mid = f64::midpoint(w.start, w.end) * sample_rate;
            mid >= core_lo && mid < core_hi
        })
        .collect()
}

fn features_to_btf(mel: &mel::MelSpectrogram) -> Vec<f32> {
    // data is frame-major [T * n_mels]; already [T, F] row-major.
    mel.data.clone()
}

fn frames_to_words(
    card: &ModelCard,
    token_ids: &[u32],
    token_frames: &[usize],
    n_samples: usize,
    enc_len: usize,
) -> Vec<Word> {
    if token_ids.is_empty() || enc_len == 0 {
        return Vec::new();
    }
    let frame_shift = n_samples as f64 / f64::from(16_000) / enc_len as f64;
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut start_f = 0usize;
    let mut last_f = 0usize;

    let flush = |cur: &mut String, start_f: usize, last_f: usize, words: &mut Vec<Word>| {
        let t = cur.replace('▁', " ").trim().to_string();
        if !t.is_empty() {
            words.push(Word {
                text: t,
                start: start_f as f64 * frame_shift,
                end: (last_f + 1) as f64 * frame_shift,
            });
        }
        cur.clear();
    };

    for (i, &id) in token_ids.iter().enumerate() {
        let piece = card
            .decoding
            .pieces
            .as_ref()
            .and_then(|p| p.get(id as usize))
            .cloned()
            .unwrap_or_default();
        let fr = token_frames.get(i).copied().unwrap_or(0);
        if piece.starts_with('▁') && !cur.is_empty() {
            flush(&mut cur, start_f, last_f, &mut words);
            start_f = fr;
        }
        if cur.is_empty() {
            start_f = fr;
        }
        cur.push_str(&piece);
        last_f = fr;
    }
    flush(&mut cur, start_f, last_f, &mut words);
    words
}

/// Open the Candle device for a resolved `--device` request.
pub fn open_device(requested: crate::config::resolve::Device) -> Result<Device, ModelError> {
    pick_device(&GigaLoadOptions {
        model: String::new(),
        device: requested,
        fp16_encoder: true,
        flash: false,
        download_root: std::path::PathBuf::new(),
    })
}

fn pick_device(options: &GigaLoadOptions) -> Result<Device, ModelError> {
    use crate::config::resolve::Device as Dev;
    match options.device {
        Dev::Cpu => Ok(Device::Cpu),
        #[cfg(all(feature = "cuda", not(any(target_os = "macos", target_os = "android"))))]
        Dev::Cuda => {
            if !crate::platform::cuda_supported() {
                return Err(ModelError::Load(
                    "CUDA is not available on this platform".into(),
                ));
            }
            Device::new_cuda(0).map_err(|e| ModelError::Load(e.to_string()))
        }
        #[cfg(all(target_os = "macos", feature = "metal"))]
        Dev::Metal => Device::new_metal(0).map_err(|e| ModelError::Load(e.to_string())),
        Dev::Auto => {
            #[cfg(all(target_os = "macos", feature = "metal"))]
            {
                if let Ok(d) = Device::new_metal(0) {
                    return Ok(d);
                }
            }
            #[cfg(all(feature = "cuda", not(any(target_os = "macos", target_os = "android"))))]
            {
                if crate::platform::cuda_device_available() {
                    if let Ok(d) = Device::new_cuda(0) {
                        return Ok(d);
                    }
                }
            }
            Ok(Device::Cpu)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f64, end: f64) -> Word {
        Word {
            text: text.to_string(),
            start,
            end,
        }
    }

    #[test]
    fn trim_keeps_words_fully_inside_core() {
        let sr = 16_000.0;
        let words = vec![word("a", 1.0, 2.0), word("b", 3.0, 4.0)];
        let out = trim_words_to_core(words, 0.0, 5.0 * sr, sr);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn trim_drops_words_whose_midpoint_falls_in_left_context() {
        let sr = 16_000.0;
        // word entirely before core_lo (2s) — this is context, not core.
        let words = vec![word("ctx", 0.0, 1.0), word("core", 3.0, 4.0)];
        let out = trim_words_to_core(words, 2.0 * sr, 10.0 * sr, sr);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "core");
    }

    #[test]
    fn trim_drops_words_whose_midpoint_falls_in_right_context() {
        let sr = 16_000.0;
        let words = vec![word("core", 1.0, 2.0), word("ctx", 8.0, 9.0)];
        let out = trim_words_to_core(words, 0.0, 5.0 * sr, sr);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "core");
    }

    #[test]
    fn trim_splits_a_word_straddling_the_boundary_by_midpoint() {
        // A single mis-decoded word whose window spans the cut: goes to whichever
        // side its midpoint sits on, so it's never counted (or dropped) twice
        // across adjacent chunks that share this exact boundary.
        let sr = 16_000.0;
        let boundary = 5.0 * sr;
        let straddling = word("boundary", 4.5, 5.4); // midpoint 4.95s, left of 5s
        let left = trim_words_to_core(vec![straddling.clone()], 0.0, boundary, sr);
        let right = trim_words_to_core(vec![straddling], boundary, 10.0 * sr, sr);
        assert_eq!(left.len(), 1);
        assert!(right.is_empty());
    }

    #[test]
    fn trim_empty_input_is_empty() {
        assert!(trim_words_to_core(Vec::new(), 0.0, 100.0, 16_000.0).is_empty());
    }
}
