//! `manifest.yml` — the "extra info attached to a context" ADR 0021 asked for.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const MANIFEST_NAME: &str = "manifest.yml";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Unix seconds. No `chrono` dependency in this workspace — every other
    /// timestamp here (`vd_artifact::paths::new_job_id`) is epoch-based too.
    pub created: u64,
    pub updated: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error("{0}: {1}")]
    Yaml(String, serde_yaml::Error),
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Manifest {
    pub fn new(name: &str) -> Self {
        let now = now_unix();
        Self {
            name: name.to_string(),
            description: String::new(),
            tags: Vec::new(),
            created: now,
            updated: now,
        }
    }

    pub fn touch(&mut self) {
        self.updated = now_unix();
    }

    pub fn read(dir: &Path) -> Result<Self, ManifestError> {
        let path = dir.join(MANIFEST_NAME);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| ManifestError::Io(path.display().to_string(), e))?;
        serde_yaml::from_str(&text).map_err(|e| ManifestError::Yaml(path.display().to_string(), e))
    }

    pub fn write(&self, dir: &Path) -> Result<(), ManifestError> {
        let path = dir.join(MANIFEST_NAME);
        let text = serde_yaml::to_string(self)
            .map_err(|e| ManifestError::Yaml(path.display().to_string(), e))?;
        std::fs::write(&path, text).map_err(|e| ManifestError::Io(path.display().to_string(), e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_read_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Manifest::new("Coaching");
        m.description = "psychology/coaching RU glossary".to_string();
        m.tags = vec!["ru".to_string(), "coaching".to_string()];
        m.write(dir.path()).unwrap();

        let read_back = Manifest::read(dir.path()).unwrap();
        assert_eq!(read_back, m);
    }

    #[test]
    fn touch_advances_updated_not_created() {
        let mut m = Manifest::new("x");
        let created = m.created;
        m.updated = 0; // force a detectable change
        m.touch();
        assert_eq!(m.created, created);
        assert!(m.updated > 0);
    }

    #[test]
    fn read_missing_manifest_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Manifest::read(dir.path()).is_err());
    }
}
