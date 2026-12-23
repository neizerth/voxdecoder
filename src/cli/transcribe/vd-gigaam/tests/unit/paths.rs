//! Platform GigaAM cache / models dir.

use std::path::PathBuf;

use vd_gigaam::paths;

#[test]
fn preferred_respects_xdg_cache_home() {
    let _guard = crate::env_lock();
    let prev = std::env::var_os("XDG_CACHE_HOME");
    // SAFETY: test process isolation; restore after.
    std::env::set_var("XDG_CACHE_HOME", "/tmp/xdg-cache-test");
    let got = paths::preferred_gigaam_cache();
    assert_eq!(got, PathBuf::from("/tmp/xdg-cache-test/gigaam"));
    match prev {
        Some(v) => std::env::set_var("XDG_CACHE_HOME", v),
        None => std::env::remove_var("XDG_CACHE_HOME"),
    }
}

#[test]
fn default_models_dir_env_override() {
    let _guard = crate::env_lock();
    let prev = std::env::var_os("VD_GIGAAM_MODELS_DIR");
    std::env::set_var("VD_GIGAAM_MODELS_DIR", "/tmp/vd-gigaam-models-test");
    assert_eq!(
        paths::default_models_dir(),
        PathBuf::from("/tmp/vd-gigaam-models-test")
    );
    match prev {
        Some(v) => std::env::set_var("VD_GIGAAM_MODELS_DIR", v),
        None => std::env::remove_var("VD_GIGAAM_MODELS_DIR"),
    }
}

#[test]
fn termux_default_cache_is_home_dot_cache_gigaam() {
    let _guard = crate::env_lock();
    let prev_home = std::env::var_os("HOME");
    let prev_xdg = std::env::var_os("XDG_CACHE_HOME");
    let prev_models = std::env::var_os("VD_GIGAAM_MODELS_DIR");
    let prev_root = std::env::var_os("VD_MODELS_DIR");
    let prev_tv = std::env::var_os("TERMUX_VERSION");
    let home = tempfile::TempDir::new().unwrap();
    std::env::set_var("HOME", home.path());
    std::env::remove_var("XDG_CACHE_HOME");
    std::env::remove_var("VD_GIGAAM_MODELS_DIR");
    std::env::remove_var("VD_MODELS_DIR");
    std::env::set_var("TERMUX_VERSION", "0.118");
    let got = paths::default_models_dir();
    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
    match prev_xdg {
        Some(v) => std::env::set_var("XDG_CACHE_HOME", v),
        None => std::env::remove_var("XDG_CACHE_HOME"),
    }
    match prev_models {
        Some(v) => std::env::set_var("VD_GIGAAM_MODELS_DIR", v),
        None => std::env::remove_var("VD_GIGAAM_MODELS_DIR"),
    }
    match prev_root {
        Some(v) => std::env::set_var("VD_MODELS_DIR", v),
        None => std::env::remove_var("VD_MODELS_DIR"),
    }
    match prev_tv {
        Some(v) => std::env::set_var("TERMUX_VERSION", v),
        None => std::env::remove_var("TERMUX_VERSION"),
    }
    assert_eq!(got, home.path().join(".cache").join("gigaam"));
}

#[test]
fn candidates_include_preferred() {
    let preferred = paths::preferred_gigaam_cache();
    let candidates = paths::gigaam_cache_candidates();
    assert!(
        candidates.contains(&preferred),
        "preferred {preferred:?} not in {candidates:?}"
    );
}
