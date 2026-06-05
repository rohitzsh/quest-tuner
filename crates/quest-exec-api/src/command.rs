use serde::{Deserialize, Serialize};

use crate::error::ExecError;
use crate::prop_defs::{allowed_prop_names, prop_def};

/// Kept for callers that only need to iterate names; prefer [`prop_def`] or
/// [`PROP_DEFS`] for validation and UI metadata.
pub const ALLOWED_PROPS: &[&str] = &[
    "debug.oculus.refreshRate",
    "debug.oculus.textureWidth",
    "debug.oculus.textureHeight",
    "debug.oculus.cpuLevel",
    "debug.oculus.gpuLevel",
    "debug.oculus.foveation.level",
    "debug.oculus.foveation.dynamic",
    "debug.oculus.experimentalEnabled",
    "debug.oculus.forceChroma",
    "debug.oculus.guardian_pause",
];

/// Legacy constant — refresh-rate values only. Use [`prop_def`] for other props.
pub const ALLOWED_REFRESH_VALUES: &[u32] = &[72, 90, 120];

/// Structured command model. No "run arbitrary string" variant — every
/// executable action is one of these typed shapes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannedCommand {
    GetProp { name: String },
    SetProp { name: String, value: String },
}

/// Coarse classification used for diagnostics / logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandClass {
    Read,
    Write,
}

impl PlannedCommand {
    pub fn class(&self) -> CommandClass {
        match self {
            PlannedCommand::GetProp { .. } => CommandClass::Read,
            PlannedCommand::SetProp { .. } => CommandClass::Write,
        }
    }

    pub fn prop_name(&self) -> &str {
        match self {
            PlannedCommand::GetProp { name } | PlannedCommand::SetProp { name, .. } => name,
        }
    }

    /// Non-executable preview for the confirmation screen.
    pub fn preview(&self) -> String {
        match self {
            PlannedCommand::GetProp { name } => format!("getprop {name}"),
            PlannedCommand::SetProp { name, value } => format!("setprop {name} {value}"),
        }
    }

    /// Validate against the allowlist and per-property value rules.
    ///
    /// Every backend MUST call this. It is the single chokepoint for all
    /// safety rules — no raw user input ever reaches here, but defence in depth
    /// means we check anyway.
    pub fn validate(&self) -> Result<(), ExecError> {
        let name = self.prop_name();

        // 1. Name must be in the allowlist (checked both against the static
        //    slice AND against PROP_DEFS so the two can't diverge silently).
        if !allowed_prop_names().any(|n| n == name) {
            return Err(ExecError::PropNotAllowed { name: name.to_string() });
        }

        // 2. For writes, validate the value via the PropDef rule.
        if let PlannedCommand::SetProp { value, .. } = self {
            match prop_def(name) {
                Some(def) if def.validate_value(value) => {}
                _ => return Err(ExecError::ValueNotAllowed { value: value.clone() }),
            }
        }
        Ok(())
    }
}

/// Captured outcome of a backend execution attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResult {
    pub class: CommandClass,
    pub preview: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub elapsed_ms: u128,
}

impl CommandResult {
    pub fn succeeded(&self) -> bool {
        matches!(self.exit_code, Some(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prop_defs::PROP_DEFS;

    #[test]
    fn rejects_unknown_prop() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.something.dangerous".into(),
            value: "120".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::PropNotAllowed { .. })));
    }

    #[test]
    fn rejects_unknown_refresh_value() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "144".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn rejects_injection_attempt() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "120; rm -rf /".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn accepts_all_prop_defaults() {
        // Every default value in the catalogue must pass validation.
        for def in PROP_DEFS {
            let cmd = PlannedCommand::SetProp {
                name: def.name.into(),
                value: def.default_value.into(),
            };
            assert!(
                cmd.validate().is_ok(),
                "default for '{}' = '{}' failed validation",
                def.name,
                def.default_value
            );
        }
    }

    #[test]
    fn accepts_valid_perf_levels() {
        for v in &["0", "1", "2", "3", "4", "5"] {
            let cmd = PlannedCommand::SetProp {
                name: "debug.oculus.cpuLevel".into(),
                value: v.to_string(),
            };
            assert!(cmd.validate().is_ok(), "cpuLevel {v} should be valid");
        }
    }

    #[test]
    fn rejects_out_of_range_perf_level() {
        // CPU max is 6 on Quest 3; 7 is always invalid.
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.cpuLevel".into(),
            value: "7".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn accepts_texture_preset_widths() {
        for v in &["1024", "1280", "1440", "1632", "2064"] {
            let cmd = PlannedCommand::SetProp {
                name: "debug.oculus.textureWidth".into(),
                value: v.to_string(),
            };
            assert!(cmd.validate().is_ok(), "textureWidth {v} should be valid");
        }
    }

    #[test]
    fn rejects_texture_width_out_of_range() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.textureWidth".into(),
            value: "63".into(), // below min
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn read_is_always_valid_for_allowed_props() {
        for name in ALLOWED_PROPS {
            let cmd = PlannedCommand::GetProp { name: name.to_string() };
            assert!(cmd.validate().is_ok(), "read of {name} should be valid");
        }
    }

    #[test]
    fn allowed_props_matches_prop_defs() {
        // Catch any drift between the two lists.
        for name in ALLOWED_PROPS {
            assert!(
                crate::prop_defs::prop_def(name).is_some(),
                "ALLOWED_PROPS contains '{name}' but PROP_DEFS has no entry for it"
            );
        }
    }
}
