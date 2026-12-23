//! OS / feature gates for CLI surface and runtime.
//!
//! Backend-specific knobs (Metal, CUDA, FlashAttention) must not appear in help
//! or be accepted as flags on platforms where they do not exist.

use std::env;

/// Compile-time FlashAttention CLI flag (hidden on macOS and Android).
pub const FLASH_SUPPORTED: bool = cfg!(not(any(target_os = "macos", target_os = "android")));

/// Whether Metal is a first-class device on this build.
pub const METAL_SUPPORTED: bool = cfg!(all(target_os = "macos", feature = "metal"));

/// Compile-time CUDA availability (cuda feature; off on macOS and Android).
pub const CUDA_SUPPORTED: bool = cfg!(all(
    feature = "cuda",
    not(any(target_os = "macos", target_os = "android"))
));

/// Termux on Android: `TERMUX_VERSION` or `$PREFIX` containing `com.termux`.
pub fn is_termux() -> bool {
    if env::var_os("TERMUX_VERSION").is_some() {
        return true;
    }
    env::var("PREFIX")
        .map(|p| p.contains("com.termux"))
        .unwrap_or(false)
}

/// CUDA is offered on this process (compile-time gate plus Termux runtime).
pub fn cuda_supported() -> bool {
    CUDA_SUPPORTED && !is_termux()
}

/// FlashAttention is offered on this process.
pub fn flash_supported() -> bool {
    FLASH_SUPPORTED && !is_termux()
}

/// Whether CUDA device 0 opens on this process.
pub fn cuda_device_available() -> bool {
    if !cuda_supported() {
        return false;
    }
    #[cfg(all(feature = "cuda", not(any(target_os = "macos", target_os = "android"))))]
    {
        return candle_core::Device::new_cuda(0).is_ok();
    }
    #[cfg(not(all(feature = "cuda", not(any(target_os = "macos", target_os = "android")))))]
    {
        false
    }
}
