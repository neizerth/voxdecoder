//! Runtime endpoint resolution on Unix / Termux.

use vd_audio::runtime::resolve_runtime_endpoint;
use vd_srv::api::Endpoint;

#[test]
fn auto_endpoint_is_uds_on_unix() {
    #[cfg(unix)]
    {
        let endpoint = resolve_runtime_endpoint(Some("auto"), None, None).unwrap();
        assert!(matches!(endpoint, Endpoint::Uds(_)));
    }
}

#[test]
fn termux_auto_endpoint_is_uds() {
    #[cfg(unix)]
    {
        let prev = std::env::var_os("TERMUX_VERSION");
        std::env::set_var("TERMUX_VERSION", "0.118");
        let endpoint = resolve_runtime_endpoint(Some("auto"), None, None).unwrap();
        match prev {
            Some(v) => std::env::set_var("TERMUX_VERSION", v),
            None => std::env::remove_var("TERMUX_VERSION"),
        }
        assert!(matches!(endpoint, Endpoint::Uds(_)));
    }
}
