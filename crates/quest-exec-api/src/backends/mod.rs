//! Concrete, platform-neutral executor backends.
//!
//! The privileged JNI backend lives in `quest-android`; these two build and
//! run anywhere so the domain layer is fully testable on the host.

mod bridge;
mod noop;
mod process;

pub use bridge::BridgeExecutor;
pub use noop::NoopExecutor;
pub use process::ProcessExecExecutor;
