# Spec Delta

## ADDED Requirements

### Requirement: Termux ffmpeg provider
On Termux, provider `ffmpeg` SHALL use `$VD_FFMPEG` when set, otherwise `ffmpeg` on `PATH`.

#### Scenario: Termux ffmpeg present
- **WHEN** Termux `vd-preprocess` runs a real DSP chain and Termux `ffmpeg` is on `PATH`
- **THEN** the chain uses that `ffmpeg`

#### Scenario: Termux ffmpeg missing
- **WHEN** Termux `vd-preprocess` needs `ffmpeg` and it is missing
- **THEN** the run fails
- **AND** the error names the missing `ffmpeg`
