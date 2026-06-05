//! ARGB colour constants (0xAARRGGBB) and layout metrics for the flat panel UI.
//! Large hit targets and high contrast suit Quest controller interaction.

pub const BG: u32 = 0xFF10_1418;
pub const PANEL: u32 = 0xFF1B_2129;
pub const TEXT: u32 = 0xFFE6_EAEE;
pub const TEXT_DIM: u32 = 0xFF8A_94A0;
pub const ACCENT: u32 = 0xFF3D_9BFE;
pub const FOCUS_BG: u32 = 0xFF26_3140;
pub const FOCUS_BAR: u32 = 0xFF3D_9BFE;
pub const OK: u32 = 0xFF4C_C38A;
pub const WARN: u32 = 0xFFE7_B84B;
pub const DISABLED: u32 = 0xFF55_5D67;

/// Layout metrics in logical pixels (scaled by the renderer).
pub const MARGIN: i32 = 40;
pub const TITLE_SCALE: i32 = 6;
pub const BODY_SCALE: i32 = 3;
pub const ITEM_SCALE: i32 = 4;
pub const ITEM_HEIGHT: i32 = 64;
pub const ITEM_GAP: i32 = 12;
