//! Named Context bundles (ADR 0021): reusable, tagged sets of dictionaries /
//! term glossaries / materials that `vd-audio --context <name>` (repeatable)
//! layers on top of the always-on autodiscovery pipeline
//! (`vd_artifact::paths::autodiscover_project_dirs` +
//! `vd_assets::sibling_dict_files`). Pure library — no CLI parsing, no
//! daemon; `vdctl context add|remove|list|show` is a thin shell over this.

pub mod manifest;
pub mod resolve;
pub mod slug;
pub mod store;

pub use manifest::{Manifest, ManifestError};
pub use resolve::{resolve_docs, ResolveError};
pub use slug::slugify;
pub use store::{
    add, contexts_root, list, remove, show, ContextDetail, ContextError, ContextSummary,
};
