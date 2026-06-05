use thiserror::Error;

/// Typed execution errors. No backend ever returns an opaque string the UI
/// has to parse — every failure is one of these shapes.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ExecError {
    #[error("property '{name}' is not on the allowlist")]
    PropNotAllowed { name: String },

    #[error("value '{value}' is not an allowed refresh rate")]
    ValueNotAllowed { value: String },

    #[error("this backend does not support reading properties")]
    ReadUnsupported,

    #[error("this backend does not support writing properties")]
    WriteUnsupported,

    #[error("the device denied the operation (permission / SELinux policy)")]
    PermissionDenied,

    #[error("failed to spawn process: {0}")]
    Spawn(String),

    #[error("backend error: {0}")]
    Backend(String),
}
