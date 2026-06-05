use serde::{Deserialize, Serialize};

use quest_exec_api::PlannedCommand;

use crate::refresh::RefreshRate;

/// A warning surfaced to the user before/after an apply. The variants are
/// closed so the UI can render each consistently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UserWarning {
    /// The target rate may not actually be honoured by every app/title.
    MayNotApplyInAllApps,
    /// The change may be session-only and reset on reboot / app transitions.
    MayBeEphemeral,
    /// A display sleep/wake cycle may be needed for the change to take effect.
    MayNeedWakeCycle,
    /// Execution is unavailable in the current capability mode.
    ExecutionUnavailable,
}

impl UserWarning {
    pub fn message(self) -> &'static str {
        match self {
            UserWarning::MayNotApplyInAllApps => {
                "120 Hz and other rates may not apply in every app or title."
            }
            UserWarning::MayBeEphemeral => {
                "This setting may be session-only and can reset after reboot or app changes."
            }
            UserWarning::MayNeedWakeCycle => {
                "You may need to sleep and wake the headset for the change to take effect."
            }
            UserWarning::ExecutionUnavailable => {
                "This device can preview the plan but cannot apply it directly."
            }
        }
    }
}

/// A validated, ready-to-show plan for moving to a target refresh rate.
///
/// A plan can always be *built and displayed* even when execution is
/// unavailable — that is an explicit acceptance criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyPlan {
    pub target: RefreshRate,
    pub commands: Vec<PlannedCommand>,
    pub requires_user_wake_cycle_hint: bool,
    pub may_be_ephemeral: bool,
    pub warnings: Vec<UserWarning>,
}

impl ApplyPlan {
    /// Build the plan for a target rate. `executable` reflects whether the
    /// current capability mode can actually run it, which only affects the
    /// warning stack — the command list is identical either way.
    pub fn for_rate(target: RefreshRate, executable: bool) -> Self {
        let commands = vec![PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: target.as_u32().to_string(),
        }];

        let mut warnings = vec![
            UserWarning::MayNotApplyInAllApps,
            UserWarning::MayBeEphemeral,
            UserWarning::MayNeedWakeCycle,
        ];
        if !executable {
            warnings.push(UserWarning::ExecutionUnavailable);
        }

        Self {
            target,
            commands,
            requires_user_wake_cycle_hint: true,
            may_be_ephemeral: true,
            warnings,
        }
    }

    /// Non-executable previews of each command, for the confirmation screen.
    pub fn previews(&self) -> Vec<String> {
        self.commands.iter().map(|c| c.preview()).collect()
    }
}

/// The terminal status of an apply attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApplyOutcome {
    /// Command ran and reported success (exit 0).
    Applied,
    /// Command ran but the device rejected it.
    Rejected,
    /// Execution was never attempted (read-only / companion mode).
    NotAttempted,
    /// The backend failed to run the command at all.
    Failed,
}

/// Recorded result of the most recent apply, for the diagnostics screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyResult {
    pub target: RefreshRate,
    pub outcome: ApplyOutcome,
    pub exit_code: Option<i32>,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use quest_exec_api::CommandClass;

    #[test]
    fn plan_always_has_one_setprop_command() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.commands[0].class(), CommandClass::Write);
        assert_eq!(plan.commands[0].prop_name(), "debug.oculus.refreshRate");
        assert_eq!(plan.previews()[0], "setprop debug.oculus.refreshRate 120");
    }

    #[test]
    fn unexecutable_plan_adds_unavailable_warning() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz90, false);
        assert!(plan.warnings.contains(&UserWarning::ExecutionUnavailable));
        // The command list is identical regardless of executability.
        assert_eq!(plan.commands, ApplyPlan::for_rate(RefreshRate::Hz90, true).commands);
    }

    #[test]
    fn executable_plan_omits_unavailable_warning() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz72, true);
        assert!(!plan.warnings.contains(&UserWarning::ExecutionUnavailable));
        assert!(plan.warnings.contains(&UserWarning::MayBeEphemeral));
    }
}
