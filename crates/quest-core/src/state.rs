use serde::{Deserialize, Serialize};

use quest_exec_api::Capability;

use crate::plan::ApplyResult;
use crate::refresh::RefreshRate;

/// The app's view of the device at a point in time. Held by the UI layer and
/// updated as capability is detected, properties are read, and applies happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceState {
    /// Last value read back from `debug.oculus.refreshRate`, if readable.
    pub current_refresh_rate: Option<u32>,
    /// The rate the user has selected in the UI (not yet necessarily applied).
    pub selected_refresh_rate: Option<RefreshRate>,
    /// The detected capability mode.
    pub capability: Capability,
    /// Outcome of the most recent apply attempt.
    pub last_apply_result: Option<ApplyResult>,
    /// Whether we have a hint that developer mode / privileged access may be
    /// needed (e.g. reads work but writes are denied).
    pub developer_mode_hint: bool,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            current_refresh_rate: None,
            selected_refresh_rate: None,
            capability: Capability::ReadOnly,
            last_apply_result: None,
            developer_mode_hint: false,
        }
    }
}

impl DeviceState {
    /// Whether the currently read rate already matches the selection.
    pub fn selection_already_active(&self) -> bool {
        match (self.current_refresh_rate, self.selected_refresh_rate) {
            (Some(cur), Some(sel)) => cur == sel.as_u32(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_when_selection_is_already_active() {
        let mut s = DeviceState::default();
        s.current_refresh_rate = Some(90);
        s.selected_refresh_rate = Some(RefreshRate::Hz90);
        assert!(s.selection_already_active());
        s.selected_refresh_rate = Some(RefreshRate::Hz120);
        assert!(!s.selection_already_active());
    }

    #[test]
    fn unknown_state_is_not_active() {
        let s = DeviceState::default();
        assert!(!s.selection_already_active());
    }
}
