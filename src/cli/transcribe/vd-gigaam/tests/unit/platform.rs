//! Termux / Android device gates.

use vd_gigaam::config::resolve::{resolve_device, Device};
use vd_gigaam::platform::{cuda_device_available, cuda_supported, flash_supported, is_termux};

fn with_termux<T>(f: impl FnOnce() -> T) -> T {
    let _guard = crate::env_lock();
    let prev_tv = std::env::var_os("TERMUX_VERSION");
    let prev_prefix = std::env::var_os("PREFIX");
    std::env::set_var("TERMUX_VERSION", "0.118");
    std::env::set_var("PREFIX", "/data/data/com.termux/files/usr");
    let out = f();
    match prev_tv {
        Some(v) => std::env::set_var("TERMUX_VERSION", v),
        None => std::env::remove_var("TERMUX_VERSION"),
    }
    match prev_prefix {
        Some(v) => std::env::set_var("PREFIX", v),
        None => std::env::remove_var("PREFIX"),
    }
    out
}

#[test]
fn termux_runtime_hides_cuda_and_flash() {
    with_termux(|| {
        assert!(is_termux());
        assert!(!cuda_supported());
        assert!(!flash_supported());
        assert!(Device::parse("cuda").is_none());
        assert_eq!(Device::parse("cpu"), Some(Device::Cpu));
        assert_eq!(Device::parse("auto"), Some(Device::Auto));
        assert_eq!(resolve_device(Device::Auto), Device::Cpu);
        let allowed = Device::allowed();
        assert!(allowed.contains(&"cpu"));
        assert!(allowed.contains(&"auto"));
        assert!(!allowed.contains(&"cuda"));
    });
}

#[test]
fn termux_cli_rejects_device_cuda() {
    with_termux(|| {
        let err =
            vd_gigaam::cli::parse_args(["vd-gigaam", "run", "-i", "a.wav", "--device", "cuda"])
                .unwrap_err();
        assert_eq!(err.exit_code(), 2);
    });
}

#[test]
fn cpu_build_hides_cuda() {
    if cfg!(feature = "cuda") {
        return;
    }
    assert!(!cuda_supported());
    assert!(Device::parse("cuda").is_none());
    assert!(!Device::allowed().contains(&"cuda"));
    let err = vd_gigaam::cli::parse_args(["vd-gigaam", "run", "-i", "a.wav", "--device", "cuda"])
        .unwrap_err();
    assert_eq!(err.exit_code(), 2);
}

#[cfg(all(feature = "cuda", not(any(target_os = "macos", target_os = "android"))))]
#[test]
fn cuda_feature_offers_cuda_off_termux() {
    if is_termux() {
        return;
    }
    assert!(cuda_supported());
    assert_eq!(Device::parse("cuda"), Some(Device::Cuda));
    assert!(Device::allowed().contains(&"cuda"));
}

#[test]
fn cuda_auto_falls_back_when_device_missing() {
    let opened = vd_gigaam::gigaam::model::open_device(Device::Auto).expect("auto device");
    if cuda_device_available() {
        assert!(cuda_supported());
        assert!(opened.is_cuda());
        return;
    }
    assert!(!cuda_device_available());
    assert!(!opened.is_cuda());
    if is_termux() {
        assert_eq!(resolve_device(Device::Auto), Device::Cpu);
        assert!(opened.is_cpu());
    } else if cfg!(all(target_os = "macos", feature = "metal")) {
        assert!(opened.is_metal() || opened.is_cpu());
    } else {
        assert!(opened.is_cpu());
    }
}
