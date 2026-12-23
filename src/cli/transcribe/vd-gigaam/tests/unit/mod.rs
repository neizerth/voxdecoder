//! Library / unit-level tests (no process spawn).

#![cfg(test)]
use std::sync::{Mutex, MutexGuard};

static ENV_LOCK: Mutex<()> = Mutex::new(());

pub fn env_lock() -> MutexGuard<'static, ()> {
    ENV_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

mod audio;
mod audio_mel;
mod catalog;
mod cli;
mod ctc;
mod golden_ctc;
mod install;
mod mel;
mod mel_golden;
mod output_paths;
mod paths;
mod platform;
mod resample;
mod rope;
