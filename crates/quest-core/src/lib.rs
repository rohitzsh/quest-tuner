//! Domain model and safety rules for the Quest tuner.
//!
//! This crate owns *what* the app does — refresh-rate presets, device state,
//! and the planning that turns a desired refresh rate into a validated
//! [`ApplyPlan`]. It has no platform dependencies and is fully unit-tested.
//!
//! It depends on `quest-exec-api` only for the shared command/capability types,
//! never on any concrete backend.

mod plan;
mod refresh;
mod safety;
mod state;

pub use plan::{ApplyOutcome, ApplyPlan, ApplyResult, PropOverride, UserWarning};
pub use refresh::RefreshRate;
pub use safety::{validate_plan, SafetyError};
pub use state::DeviceState;

// Re-export the shared execution vocabulary so downstream crates can depend on
// `quest-core` alone for the common types.
pub use quest_exec_api::{
    allowed_prop_names, prop_def, Capability, CapabilityFlags, CommandClass, CommandExecutor,
    CommandResult, ExecError, PlannedCommand, PropDef, PropValidValues, ALLOWED_PROPS,
    ALLOWED_REFRESH_VALUES, PROP_DEFS,
};
