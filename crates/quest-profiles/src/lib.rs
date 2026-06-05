//! Tuning profiles: schema, built-in presets, and JSON persistence.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use quest_core::{PropOverride, RefreshRate};

/// A named tuning profile.
///
/// `refresh_rate` is kept for display convenience and back-compat. The
/// authoritative override list is `overrides`; if the same prop appears in both
/// `refresh_rate` and `overrides`, `overrides` wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuningProfile {
    pub name: String,
    #[serde(default)]
    pub refresh_rate: Option<RefreshRate>,
    pub reapply_on_resume: bool,
    #[serde(default)]
    pub notes: Option<String>,
    /// Sparse map of property overrides this profile applies.
    /// Keys are `debug.oculus.*` names; values are the desired string values.
    #[serde(default)]
    pub overrides: HashMap<String, String>,
}

impl TuningProfile {
    /// Collect all overrides (including `refresh_rate`) as a flat list.
    pub fn all_overrides(&self) -> Vec<PropOverride> {
        let mut out: HashMap<String, String> = self.overrides.clone();
        // refresh_rate seeds the map but overrides can supersede it.
        if let Some(r) = self.refresh_rate {
            out.entry("debug.oculus.refreshRate".into())
                .or_insert_with(|| r.as_u32().to_string());
        }
        out.into_iter().map(|(name, value)| PropOverride { name, value }).collect()
    }
}

fn o(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// The built-in presets every install ships with.
pub fn builtin_presets() -> Vec<TuningProfile> {
    vec![
        TuningProfile {
            name: "Battery".into(),
            refresh_rate: Some(RefreshRate::Hz72),
            reapply_on_resume: false,
            notes: Some("Low refresh + reduced eye-buffer + low CPU/GPU.".into()),
            overrides: o(&[
                ("debug.oculus.refreshRate", "72"),
                ("debug.oculus.textureWidth", "1280"),
                ("debug.oculus.textureHeight", "1408"),
                ("debug.oculus.cpuLevel", "1"),
                ("debug.oculus.gpuLevel", "1"),
                ("debug.oculus.foveation.level", "3"),
                ("debug.oculus.foveation.dynamic", "1"),
            ]),
        },
        TuningProfile {
            name: "Balanced".into(),
            refresh_rate: Some(RefreshRate::Hz90),
            reapply_on_resume: false,
            notes: Some("Quest 3 native defaults — safe starting point.".into()),
            overrides: o(&[
                ("debug.oculus.refreshRate", "90"),
                ("debug.oculus.textureWidth", "1680"),
                ("debug.oculus.textureHeight", "1760"),
                ("debug.oculus.cpuLevel", "2"),
                ("debug.oculus.gpuLevel", "2"),
                ("debug.oculus.foveation.level", "2"),
                ("debug.oculus.foveation.dynamic", "1"),
                ("debug.oculus.forceChroma", "1"),
            ]),
        },
        TuningProfile {
            name: "Performance".into(),
            refresh_rate: Some(RefreshRate::Hz120),
            reapply_on_resume: true,
            notes: Some("120 Hz + high CPU/GPU. May fail on standard installs.".into()),
            overrides: o(&[
                ("debug.oculus.refreshRate", "120"),
                ("debug.oculus.textureWidth", "1680"),
                ("debug.oculus.textureHeight", "1760"),
                ("debug.oculus.cpuLevel", "4"),
                ("debug.oculus.gpuLevel", "4"),
                ("debug.oculus.foveation.level", "2"),
                ("debug.oculus.foveation.dynamic", "1"),
                ("debug.oculus.forceChroma", "1"),
            ]),
        },
        TuningProfile {
            name: "Quality".into(),
            refresh_rate: Some(RefreshRate::Hz90),
            reapply_on_resume: false,
            notes: Some("High eye-buffer resolution + foveation off.".into()),
            overrides: o(&[
                ("debug.oculus.refreshRate", "90"),
                ("debug.oculus.textureWidth", "1632"),
                ("debug.oculus.textureHeight", "1792"),
                ("debug.oculus.cpuLevel", "3"),
                ("debug.oculus.gpuLevel", "3"),
                ("debug.oculus.foveation.level", "0"),
                ("debug.oculus.foveation.dynamic", "0"),
                ("debug.oculus.forceChroma", "1"),
            ]),
        },
        TuningProfile {
            name: "Custom".into(),
            refresh_rate: None,
            reapply_on_resume: false,
            notes: Some("Edit individual settings.".into()),
            overrides: HashMap::new(),
        },
    ]
}

/// On-disk document: versioned wrapper around the profile list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileStore {
    pub version: u32,
    pub profiles: Vec<TuningProfile>,
    pub selected: Option<String>,
}

const CURRENT_VERSION: u32 = 2;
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

    pub fn load(dir: &Path) -> Result<Self, ProfileError> {
        let path = Self::path_in(dir);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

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

    pub fn selected_profile_mut(&mut self) -> Option<&mut TuningProfile> {
        let name = self.selected.clone()?;
        self.profiles.iter_mut().find(|p| p.name == name)
    }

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
    fn default_store_selects_balanced() {
        let store = ProfileStore::default();
        let sel = store.selected_profile().unwrap();
        assert_eq!(sel.name, "Balanced");
        assert_eq!(sel.refresh_rate, Some(RefreshRate::Hz90));
    }

    #[test]
    fn all_presets_have_refresh_rate_override() {
        for p in builtin_presets().iter().filter(|p| p.name != "Custom") {
            assert!(
                p.overrides.contains_key("debug.oculus.refreshRate"),
                "{} missing refreshRate override",
                p.name
            );
        }
    }

    #[test]
    fn all_overrides_returns_flat_list() {
        let store = ProfileStore::default();
        let p = store.selected_profile().unwrap();
        let overrides = p.all_overrides();
        assert!(overrides.iter().any(|o| o.name == "debug.oculus.refreshRate"));
        assert!(overrides.iter().any(|o| o.name == "debug.oculus.cpuLevel"));
    }

    #[test]
    fn roundtrips_through_disk() {
        let dir = std::env::temp_dir().join(format!("quest-profiles-v2-{}", std::process::id()));
        let mut store = ProfileStore::default();
        store.select("Performance");
        store.save(&dir).unwrap();
        let loaded = ProfileStore::load(&dir).unwrap();
        assert_eq!(loaded, store);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_missing_file_returns_default() {
        let dir = std::env::temp_dir().join("quest-profiles-no-file-xyz");
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(ProfileStore::load(&dir).unwrap(), ProfileStore::default());
    }
}
