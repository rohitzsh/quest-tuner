//! Execution contract for Quest property reads/writes.
//!
//! This crate is deliberately platform-agnostic. It defines:
//! - the [`CommandExecutor`] trait every backend implements,
//! - the structured [`PlannedCommand`] model (never raw shell strings),
//! - a strict [`ALLOWED_PROPS`] allowlist and value validation,
//! - capability modes, and
//! - two host-buildable backends ([`NoopExecutor`], [`ProcessExecExecutor`]).
//!
//! The privileged on-device backend lives in `quest-android` because it needs
//! JNI/NDK access, but it implements the same [`CommandExecutor`] trait so the
//! domain layer never depends on the platform.

mod backends;
mod capability;
mod command;
mod error;
pub mod prop_defs;

pub use backends::{BridgeExecutor, NoopExecutor, ProcessExecExecutor};
pub use capability::{Capability, CapabilityFlags};
pub use command::{
    CommandClass, CommandResult, PlannedCommand, ALLOWED_PROPS, ALLOWED_REFRESH_VALUES,
};
pub use error::ExecError;
pub use prop_defs::{PropDef, PropValidValues, PROP_DEFS, allowed_prop_names, prop_def};

/// The single abstraction the rest of the app talks to.
///
/// Backends are swappable without touching domain logic. A backend reports the
/// capability it can offer and refuses anything outside the allowlist.
pub trait CommandExecutor: Send + Sync {
    /// Stable identifier for diagnostics ("noop", "process", "android-jni", ...).
    fn backend_id(&self) -> &'static str;

    /// Detect what this backend can actually do on the current device.
    fn detect_capability(&self) -> Capability;

    /// Read a system property value if the backend supports reads.
    fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError>;

    /// Execute a single allowlisted planned command.
    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError>;
}
