//! Catalogue of every Quest debug property the app is allowed to touch.
//!
//! This is the only place where a property name, its human description, valid
//! values, and its default are declared. Validation, UI cycling, and the
//! allowlist are all derived from this table — nothing is hardcoded elsewhere.

/// Rules for what values a property accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropValidValues {
    /// A closed set of literal string values.
    OneOf(&'static [&'static str]),
    /// Integer range (inclusive). The UI cycles through `presets` if provided.
    IntRange {
        min: i32,
        max: i32,
        /// Representative values offered in the UI (not a hard constraint on
        /// what getprop might return — only on what the app will write).
        presets: &'static [&'static str],
    },
}

impl PropValidValues {
    /// Return `true` if `value` is acceptable for this prop.
    pub fn accepts(&self, value: &str) -> bool {
        match self {
            PropValidValues::OneOf(set) => set.contains(&value),
            PropValidValues::IntRange { min, max, .. } => value
                .parse::<i32>()
                .map(|v| v >= *min && v <= *max)
                .unwrap_or(false),
        }
    }

    /// Cycle to the next writable value from `current`. Returns the first
    /// value if `current` is not in the cycle (e.g. an unset / default read).
    pub fn next_value(&self, current: &str) -> &'static str {
        let values: &[&str] = match self {
            PropValidValues::OneOf(set) => set,
            PropValidValues::IntRange { presets, .. } => presets,
        };
        let pos = values.iter().position(|&v| v == current);
        let next = pos.map(|i| (i + 1) % values.len()).unwrap_or(0);
        values[next]
    }

    /// All writable values (for display in the profiles editor).
    pub fn choices(&self) -> &'static [&'static str] {
        match self {
            PropValidValues::OneOf(set) => set,
            PropValidValues::IntRange { presets, .. } => presets,
        }
    }
}

/// Descriptor for one Quest debug property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropDef {
    pub name: &'static str,
    pub description: &'static str,
    /// Short label used in the UI (fits in one menu line).
    pub label: &'static str,
    /// The system default (what Quest ships with / what readback shows when unset).
    pub default_value: &'static str,
    /// Unit suffix shown after the value (e.g. "Hz", "px", "").
    pub unit: &'static str,
    pub valid: PropValidValues,
}

impl PropDef {
    pub fn validate_value(&self, value: &str) -> bool {
        self.valid.accepts(value)
    }
}

// ── Refresh-rate presets ──────────────────────────────────────────────────────
// Quest 3 / 3S supports 72, 80, 90, 120. Quest 2 supports 72, 90, 120.
const REFRESH_VALUES: &[&str] = &["72", "80", "90", "120"];

// ── CPU / GPU level presets ──────────────────────────────────────────────────
// Quest 3: CPU 0-6 (levels 4+ need passthrough off; 5-6 need boost mode).
//          GPU 0-5 (levels 3+ need passthrough off; 5 needs dynamic res or trading).
const CPU_LEVELS: &[&str] = &["0", "1", "2", "3", "4", "5", "6"];
const GPU_LEVELS: &[&str] = &["0", "1", "2", "3", "4", "5"];

// ── Foveation level presets ──────────────────────────────────────────────────
const FOV_LEVELS: &[&str] = &["0", "1", "2", "3", "4"];

// ── Toggle (bool-like) ───────────────────────────────────────────────────────
const TOGGLE: &[&str] = &["0", "1"];

// ── Texture dimension presets ────────────────────────────────────────────────
// Common eye-buffer widths. Quest 3 / 3S native default: 1680.
// Quest 2 / Pro native default: 1440. No official min/max documented by Meta.
const TEX_WIDTHS: &[&str] = &["1024", "1280", "1440", "1680", "1920", "2064"];
// Heights set to roughly 1.05–1.1× the corresponding width.
// Quest 3 / 3S native default: 1760. Quest 2 / Pro native default: 1584.
const TEX_HEIGHTS: &[&str] = &["1120", "1408", "1584", "1760", "2016", "2272"];

/// Every property the app may touch. Validation and UI are derived from this.
pub const PROP_DEFS: &[PropDef] = &[
    PropDef {
        name: "debug.oculus.refreshRate",
        label: "Refresh rate",
        description: "Display refresh rate override.",
        default_value: "72",
        unit: "Hz",
        valid: PropValidValues::OneOf(REFRESH_VALUES),
    },
    PropDef {
        name: "debug.oculus.textureWidth",
        label: "Texture width",
        description: "Eye-buffer texture width override.",
        default_value: "1680",
        unit: "px",
        valid: PropValidValues::IntRange {
            min: 64,
            max: 2560,
            presets: TEX_WIDTHS,
        },
    },
    PropDef {
        name: "debug.oculus.textureHeight",
        label: "Texture height",
        description: "Eye-buffer texture height (optimal: ~1.05x width).",
        default_value: "1760",
        unit: "px",
        valid: PropValidValues::IntRange {
            min: 64,
            max: 2816,
            presets: TEX_HEIGHTS,
        },
    },
    PropDef {
        name: "debug.oculus.cpuLevel",
        label: "CPU level",
        description: "CPU performance level (0-6 on Quest 3; levels 4+ require passthrough off).",
        default_value: "2",
        unit: "",
        valid: PropValidValues::OneOf(CPU_LEVELS),
    },
    PropDef {
        name: "debug.oculus.gpuLevel",
        label: "GPU level",
        description: "GPU performance level (0-5 on Quest 3; levels 3+ require passthrough off).",
        default_value: "2",
        unit: "",
        valid: PropValidValues::OneOf(GPU_LEVELS),
    },
    PropDef {
        name: "debug.oculus.foveation.level",
        label: "Foveation level",
        description: "Fixed foveated rendering (0 = off, 4 = high, better perf/lower edge quality).",
        default_value: "2",
        unit: "",
        valid: PropValidValues::OneOf(FOV_LEVELS),
    },
    PropDef {
        name: "debug.oculus.foveation.dynamic",
        label: "Dynamic foveation",
        description: "Dynamic foveated rendering (0 = disabled, 1 = enabled).",
        default_value: "1",
        unit: "",
        valid: PropValidValues::OneOf(TOGGLE),
    },
    PropDef {
        name: "debug.oculus.experimentalEnabled",
        label: "Experimental features",
        description: "Allow access to Quest 2 experimental features.",
        default_value: "0",
        unit: "",
        valid: PropValidValues::OneOf(TOGGLE),
    },
    PropDef {
        name: "debug.oculus.forceChroma",
        label: "Chroma correction",
        description: "Chromatic aberration correction (1 = enabled).",
        default_value: "1",
        unit: "",
        valid: PropValidValues::OneOf(TOGGLE),
    },
    PropDef {
        name: "debug.oculus.guardian_pause",
        label: "Guardian pause",
        description: "Pause guardian boundary system (1 = enabled/paused).",
        default_value: "1",
        unit: "",
        valid: PropValidValues::OneOf(TOGGLE),
    },
];

/// Look up a [`PropDef`] by exact property name. Returns `None` for unknown names.
pub fn prop_def(name: &str) -> Option<&'static PropDef> {
    PROP_DEFS.iter().find(|d| d.name == name)
}

/// Flat slice of every allowed property name (derived from [`PROP_DEFS`]).
pub fn allowed_prop_names() -> impl Iterator<Item = &'static str> {
    PROP_DEFS.iter().map(|d| d.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_is_valid() {
        for def in PROP_DEFS {
            assert!(
                def.validate_value(def.default_value),
                "{}: default '{}' fails its own validation",
                def.name,
                def.default_value
            );
        }
    }

    #[test]
    fn toggle_cycles() {
        let t = PropValidValues::OneOf(TOGGLE);
        assert_eq!(t.next_value("0"), "1");
        assert_eq!(t.next_value("1"), "0");
        assert_eq!(t.next_value("unknown"), "0"); // falls back to first
    }

    #[test]
    fn int_range_accepts_within_bounds_only() {
        let r = PropValidValues::IntRange {
            min: 64,
            max: 2560,
            presets: TEX_WIDTHS,
        };
        assert!(r.accepts("1440"));
        assert!(r.accepts("64"));
        assert!(r.accepts("2560"));
        assert!(!r.accepts("63"));
        assert!(!r.accepts("2561"));
        assert!(!r.accepts("not_a_number"));
    }

    #[test]
    fn no_duplicate_names() {
        let mut names: Vec<&str> = PROP_DEFS.iter().map(|d| d.name).collect();
        let before = names.len();
        names.dedup();
        assert_eq!(names.len(), before, "duplicate names in PROP_DEFS");
    }

    #[test]
    fn lookup_works() {
        assert!(prop_def("debug.oculus.refreshRate").is_some());
        assert!(prop_def("not.a.real.prop").is_none());
    }
}
