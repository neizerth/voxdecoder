//! Published weights catalog URL / SHA / env override.

use vd_gigaam::gigaam::catalog::{
    bundle_filename, bundle_filename_gz, bundle_sha256, bundle_sha256_gz, bundle_url,
    bundle_url_gz, weights_base, WEIGHTS_BASE,
};

#[test]
fn default_bundle_url_uses_catalog_base() {
    let _guard = crate::env_lock();
    let prev = std::env::var_os("VD_GIGAAM_WEIGHTS_BASE");
    std::env::remove_var("VD_GIGAAM_WEIGHTS_BASE");
    assert_eq!(weights_base(), WEIGHTS_BASE);
    assert_eq!(
        bundle_filename("v3_e2e_ctc"),
        "gigaam-v3_e2e_ctc-safetensors.tar.zst"
    );
    assert_eq!(
        bundle_url("e2e_ctc"),
        format!("{WEIGHTS_BASE}/gigaam-v3_e2e_ctc-safetensors.tar.zst")
    );
    assert_eq!(
        bundle_filename_gz("v3_e2e_ctc"),
        "gigaam-v3_e2e_ctc-safetensors.tar.gz"
    );
    assert_eq!(
        bundle_url_gz("v3_e2e_ctc"),
        format!("{WEIGHTS_BASE}/gigaam-v3_e2e_ctc-safetensors.tar.gz")
    );
    assert!(bundle_sha256("v3_e2e_ctc").is_some());
    assert!(bundle_sha256_gz("v3_e2e_ctc").is_some());
    match prev {
        Some(v) => std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", v),
        None => std::env::remove_var("VD_GIGAAM_WEIGHTS_BASE"),
    }
}

#[test]
fn weights_base_env_override() {
    let _guard = crate::env_lock();
    let prev = std::env::var_os("VD_GIGAAM_WEIGHTS_BASE");
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", "http://127.0.0.1:9/weights/");
    assert_eq!(weights_base(), "http://127.0.0.1:9/weights");
    assert_eq!(
        bundle_url("v3_e2e_ctc"),
        "http://127.0.0.1:9/weights/gigaam-v3_e2e_ctc-safetensors.tar.zst"
    );
    match prev {
        Some(v) => std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", v),
        None => std::env::remove_var("VD_GIGAAM_WEIGHTS_BASE"),
    }
}
