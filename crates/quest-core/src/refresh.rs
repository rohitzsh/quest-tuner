use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter, EnumString};

/// The refresh rates v1 supports. Closed set by design — the safety rules only
/// ever permit these values to be written.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Display, EnumIter, EnumString,
)]
pub enum RefreshRate {
    #[strum(serialize = "72")]
    Hz72,
    #[strum(serialize = "90")]
    Hz90,
    #[strum(serialize = "120")]
    Hz120,
}

impl RefreshRate {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz72 => 72,
            Self::Hz90 => 90,
            Self::Hz120 => 120,
        }
    }

    /// Parse a raw property value (e.g. read back from `getprop`) into a known
    /// rate, if it matches one of the supported values.
    pub fn from_u32(value: u32) -> Option<Self> {
        match value {
            72 => Some(Self::Hz72),
            90 => Some(Self::Hz90),
            120 => Some(Self::Hz120),
            _ => None,
        }
    }

    /// All supported rates, low to high.
    pub fn all() -> [RefreshRate; 3] {
        [Self::Hz72, Self::Hz90, Self::Hz120]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hz72 => "72 Hz",
            Self::Hz90 => "90 Hz",
            Self::Hz120 => "120 Hz",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_through_u32() {
        for r in RefreshRate::all() {
            assert_eq!(RefreshRate::from_u32(r.as_u32()), Some(r));
        }
        assert_eq!(RefreshRate::from_u32(144), None);
    }

    #[test]
    fn display_is_bare_number() {
        assert_eq!(RefreshRate::Hz120.to_string(), "120");
    }
}
