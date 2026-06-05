use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use quest_exec_api::Capability;

use crate::plan::ApplyResult;
use crate::refresh::RefreshRate;

/// The app's view of the device at a point in time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceState {
    /// Current values of all known debug properties, read from the device.
    /// `None` means the read was not attempted or returned empty.
    pub current_props: HashMap<String, Option<String>>,
    /// The rate the user has selected in the UI (not yet necessarily applied).
    pub selected_refresh_rate: Option<RefreshRate>,
    /// The detected capability mode.
    pub capability: Capability,
    /// Outcome of the most recent apply attempt.
    pub last_apply_result: Option<ApplyResult>,
    /// Whether reads work but writes are denied (hints developer-mode / priv path required).
    pub developer_mode_hint: bool,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            current_props: HashMap::new(),
            selected_refresh_rate: None,
            capability: Capability::ReadOnly,
            last_apply_result: None,
            developer_mode_hint: false,
        }
    }
}

impl DeviceState {
    /// Convenience accessor: current `debug.oculus.refreshRate` as a `u32`, if known.
    pub fn current_refresh_rate(&self) -> Option<u32> {
        self.current_props
            .get("debug.oculus.refreshRate")
            .and_then(|v| v.as_ref())
            .and_then(|s| s.parse().ok())
    }

    /// Return the current value for `prop`, or `"—"` if unknown/unset.
    pub fn display_value(&self, prop: &str) -> String {
        match self.current_props.get(prop) {
            Some(Some(v)) => v.clone(),
            _ => "—".to_string(),
        }
    }

    /// Whether the selected rate already matches the last known current value.
    pub fn selection_already_active(&self) -> bool {
        match (self.current_refresh_rate(), self.selected_refresh_rate) {
            (Some(cur), Some(sel)) => cur == sel.as_u32(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_refresh_rate_parses_from_props() {
        let mut s = DeviceState::default();
        s.current_props
            .insert("debug.oculus.refreshRate".into(), Some("90".into()));
        assert_eq!(s.current_refresh_rate(), Some(90));
    }

    #[test]
    fn display_value_shows_dash_when_unknown() {
        let s = DeviceState::default();
        assert_eq!(s.display_value("debug.oculus.refreshRate"), "—");
    }

    #[test]
    fn selection_already_active_correct() {
        let mut s = DeviceState::default();
        s.current_props
            .insert("debug.oculus.refreshRate".into(), Some("90".into()));
        s.selected_refresh_rate = Some(RefreshRate::Hz90);
        assert!(s.selection_already_active());
        s.selected_refresh_rate = Some(RefreshRate::Hz120);
        assert!(!s.selection_already_active());
    }
}
