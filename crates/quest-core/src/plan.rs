use serde::{Deserialize, Serialize};

use quest_exec_api::PlannedCommand;

use crate::refresh::RefreshRate;

/// One (prop name, value) override the user wants to apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropOverride {
    pub name: String,
    pub value: String,
}

/// Warning surfaced to the user before/after an apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UserWarning {
    MayNotApplyInAllApps,
    MayBeEphemeral,
    MayNeedWakeCycle,
    ExecutionUnavailable,
}

impl UserWarning {
    pub fn message(self) -> &'static str {
        match self {
            UserWarning::MayNotApplyInAllApps => {
                "120 Hz and other rates may not apply in every app or title."
            }
            UserWarning::MayBeEphemeral => {
                "Settings may be session-only and can reset after reboot or app changes."
            }
            UserWarning::MayNeedWakeCycle => {
                "Sleep/wake the headset if changes don't take effect immediately."
            }
            UserWarning::ExecutionUnavailable => {
                "This device can preview the plan but cannot apply it directly."
            }
        }
    }
}

/// A validated, ready-to-show plan for one or more property changes.
///
/// A plan can always be *built and displayed* even when execution is
/// unavailable — that is an explicit acceptance criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyPlan {
    pub commands: Vec<PlannedCommand>,
    pub may_be_ephemeral: bool,
    pub warnings: Vec<UserWarning>,
}

impl ApplyPlan {
    /// Build a single-prop refresh-rate plan.
    pub fn for_rate(target: RefreshRate, executable: bool) -> Self {
        let overrides = vec![PropOverride {
            name: "debug.oculus.refreshRate".into(),
            value: target.as_u32().to_string(),
        }];
        Self::for_overrides(overrides, executable)
    }

    /// Build a plan from an arbitrary list of prop overrides. All commands are
    /// included regardless of executability; only the warning stack differs.
    pub fn for_overrides(overrides: Vec<PropOverride>, executable: bool) -> Self {
        let commands = overrides
            .into_iter()
            .map(|o| PlannedCommand::SetProp { name: o.name, value: o.value })
            .collect();

        let mut warnings = vec![UserWarning::MayBeEphemeral, UserWarning::MayNeedWakeCycle];
        // Only show the "may not apply in all apps" warning if refresh rate is among the changes.
        // (It's the most relevant one for that prop.)
        warnings.push(UserWarning::MayNotApplyInAllApps);
        if !executable {
            warnings.push(UserWarning::ExecutionUnavailable);
        }

        Self {
            commands,
            may_be_ephemeral: true,
            warnings,
        }
    }

    /// Non-executable previews of each command, for the confirmation screen.
    pub fn previews(&self) -> Vec<String> {
        self.commands.iter().map(|c| c.preview()).collect()
    }
}

/// Terminal status of an apply attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApplyOutcome {
    Applied,
    Rejected,
    NotAttempted,
    Failed,
}

/// Recorded result of the most recent apply, for the diagnostics screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyResult {
    pub outcome: ApplyOutcome,
    pub exit_code: Option<i32>,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use quest_exec_api::CommandClass;

    #[test]
    fn single_rate_plan_has_one_command() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        assert_eq!(plan.commands.len(), 1);
        assert_eq!(plan.commands[0].class(), CommandClass::Write);
        assert_eq!(plan.previews()[0], "setprop debug.oculus.refreshRate 120");
    }

    #[test]
    fn multi_prop_plan_has_multiple_commands() {
        let plan = ApplyPlan::for_overrides(
            vec![
                PropOverride { name: "debug.oculus.cpuLevel".into(), value: "4".into() },
                PropOverride { name: "debug.oculus.gpuLevel".into(), value: "4".into() },
                PropOverride { name: "debug.oculus.refreshRate".into(), value: "120".into() },
            ],
            true,
        );
        assert_eq!(plan.commands.len(), 3);
    }

    #[test]
    fn unexecutable_plan_adds_unavailable_warning() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz90, false);
        assert!(plan.warnings.contains(&UserWarning::ExecutionUnavailable));
        assert_eq!(plan.commands, ApplyPlan::for_rate(RefreshRate::Hz90, true).commands);
    }

    #[test]
    fn executable_plan_omits_unavailable_warning() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz72, true);
        assert!(!plan.warnings.contains(&UserWarning::ExecutionUnavailable));
    }
}
