use thiserror::Error;

use quest_exec_api::{allowed_prop_names, prop_def, PlannedCommand};

use crate::plan::ApplyPlan;

/// Safety-rule violations detected before anything is handed to a backend.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("plan contains no commands")]
    EmptyPlan,
    #[error("plan command targets a property that is not allowlisted: {0}")]
    DisallowedProp(String),
    #[error("plan command uses a value that is not allowed for this property: {0}")]
    DisallowedValue(String),
}

/// Re-validate a fully built plan against every safety rule.
///
/// `PlannedCommand::validate` already gates commands inside each backend. This
/// is the belt-and-suspenders check the UI runs before showing Apply, using the
/// full `PropDef` catalogue so the validation rules are always in sync.
pub fn validate_plan(plan: &ApplyPlan) -> Result<(), SafetyError> {
    if plan.commands.is_empty() {
        return Err(SafetyError::EmptyPlan);
    }
    for cmd in &plan.commands {
        let name = cmd.prop_name();
        if !allowed_prop_names().any(|n| n == name) {
            return Err(SafetyError::DisallowedProp(name.to_string()));
        }
        if let PlannedCommand::SetProp { value, .. } = cmd {
            match prop_def(name) {
                Some(def) if def.validate_value(value) => {}
                _ => return Err(SafetyError::DisallowedValue(value.clone())),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PropOverride;
    use crate::refresh::RefreshRate;
    use quest_exec_api::PROP_DEFS;

    #[test]
    fn valid_refresh_plan_passes() {
        let plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        assert!(validate_plan(&plan).is_ok());
    }

    #[test]
    fn valid_multi_prop_plan_passes() {
        let overrides = vec![
            PropOverride { name: "debug.oculus.cpuLevel".into(), value: "4".into() },
            PropOverride { name: "debug.oculus.gpuLevel".into(), value: "4".into() },
        ];
        let plan = ApplyPlan::for_overrides(overrides, true);
        assert!(validate_plan(&plan).is_ok());
    }

    #[test]
    fn empty_plan_rejected() {
        let mut plan = ApplyPlan::for_rate(RefreshRate::Hz120, true);
        plan.commands.clear();
        assert_eq!(validate_plan(&plan), Err(SafetyError::EmptyPlan));
    }

    #[test]
    fn disallowed_prop_rejected() {
        let plan = ApplyPlan {
            commands: vec![PlannedCommand::SetProp {
                name: "persist.something.evil".into(),
                value: "1".into(),
            }],
            warnings: vec![],
            may_be_ephemeral: true,
        };
        assert!(matches!(validate_plan(&plan), Err(SafetyError::DisallowedProp(_))));
    }

    #[test]
    fn all_prop_defaults_pass_plan_validation() {
        for def in PROP_DEFS {
            let plan = ApplyPlan {
                commands: vec![PlannedCommand::SetProp {
                    name: def.name.into(),
                    value: def.default_value.into(),
                }],
                warnings: vec![],
                may_be_ephemeral: true,
            };
            assert!(
                validate_plan(&plan).is_ok(),
                "default for '{}' failed plan validation",
                def.name
            );
        }
    }
}
