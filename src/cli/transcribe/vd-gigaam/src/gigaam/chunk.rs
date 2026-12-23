//! Fixed-window chunking so single-pass Conformer stays within GigaAM's ~25s training limit.
//!
//! Long audio otherwise allocates O(T²) attention buffers on Metal and hits
//! `Failed to create metal resource: Buffer`.

/// Max samples per forward pass (20s @ 16 kHz). Under the official 25s limit for headroom.
pub const MAX_CHUNK_SAMPLES: usize = 20 * 16_000;

/// Context padding added on each side of a chunk's core span (2s @ 16 kHz).
///
/// GigaAM's CTC decoder is stateless per forward pass — no hidden state carries
/// across chunk boundaries, so words spoken near a cut are decoded from truncated
/// acoustic context and come out garbled or merged. Widening the model's input by
/// this much on each side gives the encoder real context at the cut; the extra
/// words it produces there are then trimmed back to the core span in the caller,
/// keeping only the words each chunk is authoritative for.
pub const CONTEXT_SAMPLES: usize = 2 * 16_000;

/// One decode window: `ctx_*` is what gets fed to the model, `core_*` is the
/// sub-range this chunk is authoritative for after context is trimmed away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkRange {
    pub ctx_start: usize,
    pub ctx_end: usize,
    pub core_start: usize,
    pub core_end: usize,
}

/// Inclusive-exclusive windows covering `n_samples` without overlap.
pub fn chunk_ranges(n_samples: usize, max_chunk: usize) -> Vec<(usize, usize)> {
    if n_samples == 0 {
        return Vec::new();
    }
    let max_chunk = max_chunk.max(1);
    let mut out = Vec::new();
    let mut start = 0;
    while start < n_samples {
        let end = (start + max_chunk).min(n_samples);
        out.push((start, end));
        start = end;
    }
    out
}

/// Core windows covering `n_samples` without overlap, each widened by `context`
/// samples on either side (clamped to `[0, n_samples]`) for decode input.
pub fn chunk_ranges_with_context(n_samples: usize, core: usize, context: usize) -> Vec<ChunkRange> {
    chunk_ranges(n_samples, core)
        .into_iter()
        .map(|(core_start, core_end)| ChunkRange {
            ctx_start: core_start.saturating_sub(context),
            ctx_end: (core_end + context).min(n_samples),
            core_start,
            core_end,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_audio_one_chunk() {
        assert_eq!(chunk_ranges(1000, MAX_CHUNK_SAMPLES), vec![(0, 1000)]);
    }

    #[test]
    fn splits_long_audio() {
        let n = MAX_CHUNK_SAMPLES * 2 + 100;
        let ranges = chunk_ranges(n, MAX_CHUNK_SAMPLES);
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0], (0, MAX_CHUNK_SAMPLES));
        assert_eq!(ranges[1], (MAX_CHUNK_SAMPLES, MAX_CHUNK_SAMPLES * 2));
        assert_eq!(ranges[2], (MAX_CHUNK_SAMPLES * 2, n));
    }

    #[test]
    fn empty() {
        assert!(chunk_ranges(0, MAX_CHUNK_SAMPLES).is_empty());
    }

    #[test]
    fn context_widens_interior_chunks_on_both_sides() {
        let core = 1000;
        let ctx = 100;
        let n = core * 3;
        let ranges = chunk_ranges_with_context(n, core, ctx);
        assert_eq!(ranges.len(), 3);

        assert_eq!(ranges[0].core_start, 0);
        assert_eq!(ranges[0].core_end, 1000);
        assert_eq!(ranges[0].ctx_start, 0, "first chunk has no left neighbor");
        assert_eq!(ranges[0].ctx_end, 1100);

        assert_eq!(ranges[1].core_start, 1000);
        assert_eq!(ranges[1].core_end, 2000);
        assert_eq!(ranges[1].ctx_start, 900);
        assert_eq!(ranges[1].ctx_end, 2100);

        assert_eq!(ranges[2].core_start, 2000);
        assert_eq!(ranges[2].core_end, 3000);
        assert_eq!(ranges[2].ctx_start, 1900);
        assert_eq!(ranges[2].ctx_end, 3000, "last chunk has no right neighbor");
    }

    #[test]
    fn context_clamped_when_audio_shorter_than_one_context_pad() {
        let ranges = chunk_ranges_with_context(50, 1000, 100);
        assert_eq!(
            ranges,
            vec![ChunkRange {
                ctx_start: 0,
                ctx_end: 50,
                core_start: 0,
                core_end: 50
            }]
        );
    }

    #[test]
    fn context_empty_audio() {
        assert!(chunk_ranges_with_context(0, MAX_CHUNK_SAMPLES, CONTEXT_SAMPLES).is_empty());
    }
}
