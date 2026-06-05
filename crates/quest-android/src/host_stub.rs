//! Off-device stub so the workspace builds and tests on the host. The real
//! implementation lives in `android_impl`/`jni_info` behind a `target_os`
//! gate. The host executor delegates to the experimental process backend so
//! `cargo run` on a dev box still exercises the same code paths where possible.

use quest_exec_api::{
    Capability, CommandExecutor, CommandResult, ExecError, PlannedCommand, ProcessExecExecutor,
};

/// Stand-in for the on-device executor when not building for Android.
#[derive(Debug, Default, Clone, Copy)]
pub struct AndroidExecutor {
    inner: ProcessExecExecutor,
}

impl CommandExecutor for AndroidExecutor {
    fn backend_id(&self) -> &'static str {
        "android-host-stub"
    }
    fn detect_capability(&self) -> Capability {
        // Off-device we cannot offer a privileged path.
        match self.inner.detect_capability() {
            Capability::PrivilegedOnDevice => Capability::CompanionRequired,
            other => other,
        }
    }
    fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError> {
        self.inner.read_prop(name)
    }
    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        self.inner.run(cmd)
    }
}

/// Diagnostic identity (empty off-device).
#[derive(Debug, Clone, Default)]
pub struct AppInfo {
    pub package_name: Option<String>,
    pub device_model: Option<String>,
}

pub fn app_info() -> AppInfo {
    AppInfo::default()
}
