use crate::{
    capability::{Capability, CapabilityFlags},
    command::{CommandResult, PlannedCommand},
    error::ExecError,
    CommandExecutor,
};

/// The safe default. Validates commands (so the UI can still preview a plan)
/// but never executes anything and reports [`Capability::ReadOnly`].
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopExecutor;

impl CommandExecutor for NoopExecutor {
    fn backend_id(&self) -> &'static str {
        "noop"
    }

    fn detect_capability(&self) -> Capability {
        Capability::from_flags(CapabilityFlags::RENDER)
    }

    fn read_prop(&self, _name: &str) -> Result<Option<String>, ExecError> {
        Err(ExecError::ReadUnsupported)
    }

    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        // Still enforce the allowlist so a bad plan is rejected consistently,
        // then refuse to actually run it.
        cmd.validate()?;
        Err(ExecError::WriteUnsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_is_read_only_and_never_runs() {
        let exec = NoopExecutor;
        assert_eq!(exec.detect_capability(), Capability::ReadOnly);
        assert!(exec.read_prop("debug.oculus.refreshRate").is_err());
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "120".into(),
        };
        assert_eq!(exec.run(&cmd), Err(ExecError::WriteUnsupported));
    }

    #[test]
    fn noop_still_rejects_bad_plan() {
        let exec = NoopExecutor;
        let cmd = PlannedCommand::SetProp {
            name: "not.allowed".into(),
            value: "120".into(),
        };
        assert!(matches!(exec.run(&cmd), Err(ExecError::PropNotAllowed { .. })));
    }
}
