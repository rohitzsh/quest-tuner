//! On-device executor. Reads use the native property API (no process spawn);
//! write *attempts* go through `setprop`, which is expected to be denied on a
//! standard (non-privileged) Quest install — and that denial is captured, not
//! hidden.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::process::Command;
use std::time::Instant;

use tracing::warn;

use quest_exec_api::{
    Capability, CapabilityFlags, CommandClass, CommandExecutor, CommandResult, ExecError,
    PlannedCommand,
};

// Android libc: int __system_property_get(const char* name, char* value);
// `value` must point to a buffer of at least PROP_VALUE_MAX (92) bytes.
const PROP_VALUE_MAX: usize = 92;
extern "C" {
    fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
}

fn read_property(name: &str) -> Option<String> {
    let cname = CString::new(name).ok()?;
    let mut buf = [0 as c_char; PROP_VALUE_MAX];
    let len = unsafe { __system_property_get(cname.as_ptr(), buf.as_mut_ptr()) };
    if len <= 0 {
        return None;
    }
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// The privileged-path executor used on Quest. JNI access for diagnostics is
/// isolated in [`crate::jni_info`].
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidExecutor;

impl AndroidExecutor {
    fn attempt_setprop(&self, name: &str, value: &str, preview: String) -> Result<CommandResult, ExecError> {
        let start = Instant::now();
        let output = Command::new("setprop")
            .args([name, value])
            .output()
            .map_err(|e| ExecError::Spawn(e.to_string()))?;
        Ok(CommandResult {
            class: CommandClass::Write,
            preview,
            exit_code: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            elapsed_ms: start.elapsed().as_millis(),
        })
    }
}

impl CommandExecutor for AndroidExecutor {
    fn backend_id(&self) -> &'static str {
        "android-jni"
    }

    fn detect_capability(&self) -> Capability {
        // We can reliably confirm reads via the native property API. We do NOT
        // probe writes (that would be a side effect), so a standard install
        // reports CompanionRequired and the UI shows a preview-only plan.
        let mut flags = CapabilityFlags::RENDER;
        if read_property("ro.build.version.sdk").is_some() {
            flags |= CapabilityFlags::READ_PROP;
        } else {
            warn!("native property read unavailable");
        }
        Capability::from_flags(flags)
    }

    fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError> {
        PlannedCommand::GetProp { name: name.to_string() }.validate()?;
        Ok(read_property(name))
    }

    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        cmd.validate()?;
        match cmd {
            PlannedCommand::GetProp { name } => {
                let value = read_property(name).unwrap_or_default();
                Ok(CommandResult {
                    class: CommandClass::Read,
                    preview: cmd.preview(),
                    exit_code: Some(0),
                    stdout: value,
                    stderr: String::new(),
                    elapsed_ms: 0,
                })
            }
            PlannedCommand::SetProp { name, value } => {
                self.attempt_setprop(name, value, cmd.preview())
            }
        }
    }
}
