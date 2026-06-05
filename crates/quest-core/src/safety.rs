use thiserror::Error;

use quest_exec_api::{PlannedCommand, ALLOWED_PROPS, ALLOWED_REFRESH_VALUES};

use crate::plan::ApplyPlan;

/// Safety-rule violations detected before anything is handed to a backend.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("plan contains no commands")]
    EmptyPlan,
    #[error("plan command targets a property that is not allowlisted: {0}")]
    DisallowedProp(String),
    #[error("plan command uses a value that is not an allowed refresh rate: {0}")]
    DisallowedValue(String),
    #[error("plan target {target} does not match its command value {value}")]
    TargetMismatch { target: u32, value: String },
}

/// Re-validate a fully built plan against every safety rule.
///
/// `PlannedCommand::validate` already gates individual commands inside the
/// backends; this is the belt-and-suspenders check the UI runs before showing
/// an Apply button, and it additionally checks plan-level invariants (the
/// command value must match the plan's stated target).
pub fn validate_plan(plan: &ApplyPlan) -> Result<(), SafetyError> {
    if plan.commands.is_empty() {
        return Err(SafetyError::EmptyPlan);
    }
    let target = plan.target.as_u32();
    for cmd in &plan.commands {
        if !ALLOWED_PROPS.contains(&cmd.prop_name()) {
            return Err(SafetyError::DisallowedProp(cmd.prop_name().to_string()));
        }
        if let PlannedCommand::SetProp { value, .. } = cmd {
            let parsed: u32 = value
                .parse()
                .map_err(|_| SafetyError::DisallowedValue(value.clone()))?;
            if !ALLOWED_REFRESH_VALUES.contains(&parsed) {
                return Err(SafetyError::DisallowedValue(value.clone()));
            }
            if parsed != target {
                return Err(SafetyError::TargetMismatch {
                    target,
                    value: value.clone(),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refresh::RefreshRate;

    #[test]
    fn valid_plan_passes() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        assert!(validate_plan(&plan).is_ok());
    }

    #[test]
    fn empty_plan_rejected() {
        let mut plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        plan.commands.clear();
        assert_eq!(validate_plan(&plan), Err(SafetyError::EmptyPlan));
    }

    #[test]
    fn target_value_mismatch_rejected() {
        let mut plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        plan.commands = vec![PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "90".into(),
        }];
        assert!(matches!(
            validate_plan(&plan),
            Err(SafetyError::TargetMismatch { .. })
        ));
    }
}
