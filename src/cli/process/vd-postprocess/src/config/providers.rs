//! Cloud postprocess provider registry (ADR 0022).
//!
//! Moved to the standalone `vd-providers` crate so lighter callers (`vdctl`,
//! `vd-fix-ai`) can read/write `voxdecoder.config.json` without this crate's
//! HTTP dependencies — re-exported here so existing call sites are unaffected.

pub use vd_providers::{
    canonicalize_fix_ai_backend, canonicalize_provider_type, env_var_name, get_field,
    get_fix_ai_backend, global_config_path, is_known_fix_ai_backend, is_known_provider_field,
    load_providers, load_providers_from, local_config_path, mask_secret, resolve_api_key,
    resolve_credential, resolve_fix_ai_backend, resolve_fix_ai_backend_from, set_field,
    set_fix_ai_backend, FixAiConfig, ProviderConfig, ProvidersFile, DEFAULT_FIX_AI_BACKEND,
    DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS, FIX_AI_BACKENDS, PROVIDER_OPTION_FIELDS,
    PROVIDER_TOP_FIELDS,
};
