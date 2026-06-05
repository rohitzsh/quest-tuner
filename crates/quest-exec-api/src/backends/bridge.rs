use crate::{
    capability::{Capability, CapabilityFlags},
    command::{CommandResult, PlannedCommand},
    error::ExecError,
    CommandExecutor,
};

/// **Reserved.** Placeholder for a future privileged-helper path (an on-device
/// or external bridge that can run allowlisted commands without root).
///
/// Until such a path is validated for Quest it advertises
/// [`Capability::CompanionRequired`] — it can build/preview a plan but routes
/// execution elsewhere. Wiring a real bridge means giving this `WRITE_PROP`
/// and implementing `run`, with no changes to the domain layer.
#[derive(Debug, Default, Clone, Copy)]
pub struct BridgeExecutor;

impl CommandExecutor for BridgeExecutor {
    fn backend_id(&self) -> &'static str {
        "bridge"
    }

    fn detect_capability(&self) -> Capability {
        Capability::from_flags(CapabilityFlags::RENDER | CapabilityFlags::READ_PROP)
    }

    fn read_prop(&self, _name: &str) -> Result<Option<String>, ExecError> {
        // No bridge connected yet.
        Ok(None)
    }

    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        cmd.validate()?;
        Err(ExecError::Backend(
            "no privileged bridge is connected".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_is_companion_mode_and_refuses_execution() {
        let exec = BridgeExecutor;
        assert_eq!(exec.detect_capability(), Capability::CompanionRequired);
        let cmd = PlannedCommand::SetProp {
            name: "debug.oculus.refreshRate".into(),
            value: "120".into(),
        };
        assert!(matches!(exec.run(&cmd), Err(ExecError::Backend(_))));
    }
}
