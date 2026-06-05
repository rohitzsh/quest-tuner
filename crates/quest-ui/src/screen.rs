//! Screen identity, focusable-item actions, and the render-ready view model.

/// The MVP screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Apply,
    Diagnostics,
    Help,
    /// Inline value picker for a single property (index into `PROP_DEFS`).
    EditProp { prop_index: usize },
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Screen::Home => "QUEST TUNER",
            Screen::Profiles => "PROFILES",
            Screen::Apply => "APPLY",
            Screen::Diagnostics => "DIAGNOSTICS",
            Screen::Help => "HELP",
            Screen::EditProp { .. } => "EDIT PROPERTY",
        }
    }
}

/// What activating a focused item does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Go(Screen),
    SelectProfile(usize),
    ConfirmApply,
    RefreshRead,
    Back,
    /// Set a property to a specific value from the EditProp picker.
    SetPropValue { prop_index: usize, value: String },
}

/// A focusable menu item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub action: Action,
    pub enabled: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, action: Action) -> Self {
        Self { label: label.into(), action, enabled: true }
    }
    pub fn disabled(label: impl Into<String>, action: Action) -> Self {
        Self { label: label.into(), action, enabled: false }
    }
}

/// A non-interactive body line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyLine {
    pub text: String,
    pub style: LineStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStyle {
    Normal,
    Dim,
    Ok,
    Warn,
    Accent,
}

impl BodyLine {
    pub fn normal(t: impl Into<String>) -> Self { Self { text: t.into(), style: LineStyle::Normal } }
    pub fn dim(t: impl Into<String>) -> Self { Self { text: t.into(), style: LineStyle::Dim } }
    pub fn ok(t: impl Into<String>) -> Self { Self { text: t.into(), style: LineStyle::Ok } }
    pub fn warn(t: impl Into<String>) -> Self { Self { text: t.into(), style: LineStyle::Warn } }
    pub fn accent(t: impl Into<String>) -> Self { Self { text: t.into(), style: LineStyle::Accent } }
}

/// Everything the renderer needs for one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewModel {
    pub title: String,
    pub body: Vec<BodyLine>,
    pub items: Vec<MenuItem>,
    pub focus: usize,
}
