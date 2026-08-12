//! Cloud postprocess provider registry (ADR 0022). Moved to the standalone
//! `vd-providers` crate so lighter callers (`vdctl`, `vd-fix-ai`) can read/
//! write `voxdecoder.config.json` without this crate's HTTP dependencies —
//! re-exported here so existing call sites are unaffected.

pub use vd_providers::{
    canonicalize_provider_type, env_var_name, get_field, global_config_path, load_providers,
    load_providers_from, local_config_path, mask_secret, resolve_api_key, resolve_credential,
    set_field, ProviderConfig, ProvidersFile,
};
