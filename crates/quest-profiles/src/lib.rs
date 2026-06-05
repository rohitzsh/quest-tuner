//! Tuning profiles: schema, built-in presets, and JSON persistence.
//!
//! The store is a plain JSON document so it can be inspected and edited during
//! testing. Persistence is filesystem-based; on device the caller supplies the
//! app's private data directory.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use quest_core::RefreshRate;

/// A named tuning profile. `refresh_rate` is optional so a "Custom" profile can
/// exist before the user picks a rate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuningProfile {
    pub name: String,
    pub refresh_rate: Option<RefreshRate>,
    /// Re-apply this profile when the app resumes (rates can reset on
    /// transitions, so high-refresh profiles opt in).
    pub reapply_on_resume: bool,
    pub notes: Option<String>,
}

impl TuningProfile {
    pub fn new(name: impl Into<String>, refresh_rate: Option<RefreshRate>) -> Self {
        Self {
            name: name.into(),
            refresh_rate,
            reapply_on_resume: false,
            notes: None,
        }
    }
}

/// The built-in presets every install ships with.
pub fn builtin_presets() -> Vec<TuningProfile> {
    vec![
        TuningProfile {
            name: "Battery".into(),
            refresh_rate: Some(RefreshRate::Hz72),
            reapply_on_resume: false,
            notes: Some("Conservative profile.".into()),
        },
        TuningProfile {
            name: "Balanced".into(),
            refresh_rate: Some(RefreshRate::Hz90),
            reapply_on_resume: false,
            notes: Some("Default smoothness profile.".into()),
        },
        TuningProfile {
            name: "120 Hz".into(),
            refresh_rate: Some(RefreshRate::Hz120),
            reapply_on_resume: true,
            notes: Some("High refresh, may fail or reset.".into()),
        },
        TuningProfile {
            name: "Custom".into(),
            refresh_rate: None,
            reapply_on_resume: false,
            notes: Some("For future extension.".into()),
        },
    ]
}

/// The on-disk document: a versioned wrapper around the profile list plus the
/// name of the currently selected profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileStore {
    pub version: u32,
    pub profiles: Vec<TuningProfile>,
    pub selected: Option<String>,
}

const CURRENT_VERSION: u32 = 1;
const STORE_FILE: &str = "profiles.json";

impl Default for ProfileStore {
    fn default() -> Self {
        let profiles = builtin_presets();
        let selected = profiles.iter().find(|p| p.name == "Balanced").map(|p| p.name.clone());
        Self {
            version: CURRENT_VERSION,
            profiles,
            selected,
        }
    }
}

#[derive(Debug, Error)]
pub enum ProfileError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl ProfileStore {
    fn path_in(dir: &Path) -> PathBuf {
        dir.join(STORE_FILE)
    }

    /// Load the store from `dir/profiles.json`, falling back to defaults when
    /// the file does not yet exist.
    pub fn load(dir: &Path) -> Result<Self, ProfileError> {
        let path = Self::path_in(dir);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Persist the store to `dir/profiles.json`, creating the directory if
    /// needed.
    pub fn save(&self, dir: &Path) -> Result<(), ProfileError> {
        std::fs::create_dir_all(dir)?;
        let bytes = serde_json::to_vec_pretty(self)?;
        std::fs::write(Self::path_in(dir), bytes)?;
        Ok(())
    }

    pub fn selected_profile(&self) -> Option<&TuningProfile> {
        let name = self.selected.as_ref()?;
        self.profiles.iter().find(|p| &p.name == name)
    }

    /// Select a profile by name; returns false if no such profile exists.
    pub fn select(&mut self, name: &str) -> bool {
        if self.profiles.iter().any(|p| p.name == name) {
            self.selected = Some(name.to_string());
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_store_selects_balanced_90hz() {
        let store = ProfileStore::default();
        let sel = store.selected_profile().unwrap();
        assert_eq!(sel.name, "Balanced");
        assert_eq!(sel.refresh_rate, Some(RefreshRate::Hz90));
    }

    #[test]
    fn presets_cover_all_supported_rates() {
        let store = ProfileStore::default();
        for rate in RefreshRate::all() {
            assert!(
                store.profiles.iter().any(|p| p.refresh_rate == Some(rate)),
                "missing preset for {rate:?}"
            );
        }
    }

    #[test]
    fn select_unknown_profile_fails() {
        let mut store = ProfileStore::default();
        assert!(!store.select("Nonexistent"));
        assert!(store.select("120 Hz"));
        assert_eq!(store.selected_profile().unwrap().refresh_rate, Some(RefreshRate::Hz120));
    }

    #[test]
    fn roundtrips_through_disk() {
        let dir = std::env::temp_dir().join(format!("quest-profiles-test-{}", std::process::id()));
        let mut store = ProfileStore::default();
        store.select("120 Hz");
        store.save(&dir).unwrap();

        let loaded = ProfileStore::load(&dir).unwrap();
        assert_eq!(loaded, store);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_missing_file_returns_default() {
        let dir = std::env::temp_dir().join("quest-profiles-does-not-exist-xyz");
        std::fs::remove_dir_all(&dir).ok();
        let loaded = ProfileStore::load(&dir).unwrap();
        assert_eq!(loaded, ProfileStore::default());
    }
}
