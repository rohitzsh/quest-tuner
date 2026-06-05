use serde::{Deserialize, Serialize};

bitflags::bitflags! {
    /// Fine-grained capabilities a backend may advertise.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct CapabilityFlags: u8 {
        /// The backend can render UI / inspect static state.
        const RENDER     = 0b0000_0001;
        /// The backend can read system properties (`getprop`).
        const READ_PROP  = 0b0000_0010;
        /// The backend has a verified path to write properties (`setprop`).
        const WRITE_PROP = 0b0000_0100;
    }
}

/// The three coarse execution modes the UI reasons about.
///
/// Mirrors the spec's capability table. The flags carry the detail; the variant
/// carries the headline the UI shows the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    /// Render + maybe inspect only. Apply button disabled.
    ReadOnly,
    /// A valid plan can be built and shown, but execution needs another path.
    CompanionRequired,
    /// A verified working path exists to execute allowlisted commands.
    PrivilegedOnDevice,
}

impl Capability {
    /// Derive the coarse mode from raw capability flags.
    pub fn from_flags(flags: CapabilityFlags) -> Self {
        if flags.contains(CapabilityFlags::WRITE_PROP) {
            Capability::PrivilegedOnDevice
        } else if flags.contains(CapabilityFlags::READ_PROP) {
            // We can read but not write: a companion/handoff is required to apply.
            Capability::CompanionRequired
        } else {
            Capability::ReadOnly
        }
    }

    /// Whether the Apply action should be enabled for this mode.
    pub fn can_apply(self) -> bool {
        matches!(self, Capability::PrivilegedOnDevice)
    }

    /// Whether property reads should be attempted.
    pub fn can_read(self) -> bool {
        !matches!(self, Capability::ReadOnly)
    }

    /// Short human-facing label.
    pub fn label(self) -> &'static str {
        match self {
            Capability::ReadOnly => "Read only",
            Capability::CompanionRequired => "Companion required",
            Capability::PrivilegedOnDevice => "Privileged on-device",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_promote_to_correct_mode() {
        assert_eq!(Capability::from_flags(CapabilityFlags::empty()), Capability::ReadOnly);
        assert_eq!(
            Capability::from_flags(CapabilityFlags::RENDER),
            Capability::ReadOnly
        );
        assert_eq!(
            Capability::from_flags(CapabilityFlags::READ_PROP),
            Capability::CompanionRequired
        );
        assert_eq!(
            Capability::from_flags(CapabilityFlags::READ_PROP | CapabilityFlags::WRITE_PROP),
            Capability::PrivilegedOnDevice
        );
    }

    #[test]
    fn apply_only_when_privileged() {
        assert!(!Capability::ReadOnly.can_apply());
        assert!(!Capability::CompanionRequired.can_apply());
        assert!(Capability::PrivilegedOnDevice.can_apply());
    }
}
