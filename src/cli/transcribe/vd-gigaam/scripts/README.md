# Maintainer / CI only — not linked into the binary.

## Convert checkpoint → SafeTensors

```bash
cd src/cli/transcribe/vd-gigaam/scripts
python3 -m venv .venv && source .venv/bin/activate
pip install -r requirements.txt
python convert_ckpt.py ~/.cache/gigaam/v3_e2e_ctc.ckpt -o ../models/v3_e2e_ctc
```

Writes `model.safetensors`, `model.json` (incl. SPM pieces), and `tokenizer.model`.

## Pack and publish a converted bundle

```bash
tar -cf - -C ../models/v3_e2e_ctc model.safetensors model.json tokenizer.model \
  | zstd -19 -o gigaam-v3_e2e_ctc-safetensors.tar.zst
shasum -a 256 gigaam-v3_e2e_ctc-safetensors.tar.zst
```

Publish the archive at `{VD_GIGAAM_WEIGHTS_BASE or catalog WEIGHTS_BASE}/gigaam-v3_e2e_ctc-safetensors.tar.zst` and record the SHA-256 in `src/gigaam/catalog.rs`. Keep the previous `.tar.gz` asset as an install fallback until clients have moved.

User `vd-gigaam install MODEL` downloads that bundle. Convert runs only as a fallback when the bundle is unavailable and this convert environment is present (`scripts/convert_ckpt.py` or `VD_GIGAAM_CONVERT_SCRIPT`, plus a Python with convert deps or `scripts/.venv`).

## Golden mel dump

```bash
python dump_golden.py path/to.wav -o ../fixtures/golden/example_mel.npy
```

## Run converted CTC model

```bash
cargo run -p vd-gigaam -- run -i sample.wav -m v3_e2e_ctc \
  --download-root src/cli/transcribe/vd-gigaam/models --device cpu
```

Runtime path stays Rust-only (see README).
