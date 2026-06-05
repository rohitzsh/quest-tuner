use std::process::Command;
use std::time::Instant;

use tracing::warn;

use crate::{
    capability::{Capability, CapabilityFlags},
    command::{CommandClass, CommandResult, PlannedCommand},
    error::ExecError,
    CommandExecutor,
};

/// **Experimental.** Attempts the operation via a local child process
/// (`getprop` / `setprop`), exactly as a shell would, but only ever from the
/// structured command model — never from user text.
///
/// Whether a write succeeds depends on the process's permissions and the
/// device SELinux policy, not on the language. On a standard (non-rooted,
/// non-privileged) Quest install, `setprop` is expected to fail; this backend
/// captures that failure cleanly rather than pretending it worked.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessExecExecutor;

impl ProcessExecExecutor {
    /// Probe for write capability without mutating anything observable.
    ///
    /// We can confirm reads by running `getprop` and checking the exit code.
    /// We deliberately do NOT probe writes here (that would be a side effect);
    /// write capability is only confirmed by an actual, user-initiated apply.
    fn probe_flags(&self) -> CapabilityFlags {
        let mut flags = CapabilityFlags::RENDER;
        match Command::new("getprop").arg("ro.build.version.sdk").output() {
            Ok(out) if out.status.success() => {
                flags |= CapabilityFlags::READ_PROP;
            }
            Ok(_) => {}
            Err(e) => warn!("getprop probe failed to spawn: {e}"),
        }
        flags
    }

    fn exec(&self, program: &str, args: &[&str], class: CommandClass, preview: String) -> Result<CommandResult, ExecError> {
        let start = Instant::now();
        let output = Command::new(program)
            .args(args)
            .output()
            .map_err(|e| ExecError::Spawn(e.to_string()))?;
        let elapsed_ms = start.elapsed().as_millis();
        Ok(CommandResult {
            class,
            preview,
            exit_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            elapsed_ms,
        })
    }
}

impl CommandExecutor for ProcessExecExecutor {
    fn backend_id(&self) -> &'static str {
        "process"
    }

    fn detect_capability(&self) -> Capability {
        Capability::from_flags(self.probe_flags())
    }

    fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError> {
        // Validate the name through the same gate writes use.
        PlannedCommand::GetProp { name: name.to_string() }.validate()?;
        let result = self.exec(
            "getprop",
            &[name],
            CommandClass::Read,
            format!("getprop {name}"),
        )?;
        if result.succeeded() {
            // getprop prints an empty line for an unset property.
            if result.stdout.is_empty() {
                Ok(None)
            } else {
                Ok(Some(result.stdout))
            }
        } else {
            Ok(None)
        }
    }

    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        cmd.validate()?;
        match cmd {
            PlannedCommand::GetProp { name } => {
                self.exec("getprop", &[name], CommandClass::Read, cmd.preview())
            }
            PlannedCommand::SetProp { name, value } => self.exec(
                "setprop",
                &[name, value],
                CommandClass::Write,
                cmd.preview(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_validates_before_spawning() {
        // A disallowed command must be rejected by validation, never spawned,
        // regardless of whether getprop/setprop exist on the host.
        let exec = ProcessExecExecutor;
        let cmd = PlannedCommand::SetProp {
            name: "persist.something".into(),
            value: "120".into(),
        };
        assert!(matches!(exec.run(&cmd), Err(ExecError::PropNotAllowed { .. })));
    }
}
