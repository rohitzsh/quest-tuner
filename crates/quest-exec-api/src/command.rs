use serde::{Deserialize, Serialize};

use crate::error::ExecError;

/// The only property the v1 allowlist permits writing.
///
/// Community references show `debug.oculus.refreshRate` as the known
/// refresh-rate override; Meta documents Quest property changes via
/// `setprop` over ADB shell.
pub const ALLOWED_PROPS: &[&str] = &["debug.oculus.refreshRate"];

/// The only refresh-rate values v1 will write.
pub const ALLOWED_REFRESH_VALUES: &[u32] = &[72, 90, 120];

/// Structured command model. There is intentionally no "run arbitrary string"
/// variant — every executable action is one of these typed shapes.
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

    /// The property name this command targets.
    pub fn prop_name(&self) -> &str {
        match self {
            PlannedCommand::GetProp { name } | PlannedCommand::SetProp { name, .. } => name,
        }
    }

    /// A human-readable, non-executable preview of the action.
    ///
    /// This is for display only; backends never build a command from this text.
    pub fn preview(&self) -> String {
        match self {
            PlannedCommand::GetProp { name } => format!("getprop {name}"),
            PlannedCommand::SetProp { name, value } => format!("setprop {name} {value}"),
        }
    }

    /// Validate this command against the allowlist and value rules.
    ///
    /// Every backend MUST call this before doing anything. It is the single
    /// chokepoint that enforces the safety rules from the spec.
    pub fn validate(&self) -> Result<(), ExecError> {
        let name = self.prop_name();
        if !ALLOWED_PROPS.contains(&name) {
            return Err(ExecError::PropNotAllowed {
                name: name.to_string(),
            });
        }
        if let PlannedCommand::SetProp { value, .. } = self {
            let parsed: u32 = value
                .parse()
                .map_err(|_| ExecError::ValueNotAllowed { value: value.clone() })?;
            if !ALLOWED_REFRESH_VALUES.contains(&parsed) {
                return Err(ExecError::ValueNotAllowed { value: value.clone() });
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

    #[test]
    fn rejects_unknown_prop() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.something.dangerous".into(),
            value: "120".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::PropNotAllowed { .. })));
    }

    #[test]
    fn rejects_unknown_value() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "144".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn rejects_non_numeric_value() {
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "120; rm -rf /".into(),
        };
        assert!(matches!(cmd.validate(), Err(ExecError::ValueNotAllowed { .. })));
    }

    #[test]
    fn accepts_allowlisted_write() {
        for v in ALLOWED_REFRESH_VALUES {
            let cmd = PlannedCommand::SetProp {
                name: "debug.oculus.refreshRate".into(),
                value: v.to_string(),
            };
            assert!(cmd.validate().is_ok());
        }
    }

    #[test]
    fn accepts_allowlisted_read() {
        let cmd = PlannedCommand::GetProp {
            name: "debug.oculus.refreshRate".into(),
        };
        assert!(cmd.validate().is_ok());
        assert_eq!(cmd.preview(), "getprop debug.oculus.refreshRate");
    }
}
