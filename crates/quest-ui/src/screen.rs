//! Screen identity, focusable-item actions, and the render-ready view model.

use quest_core::RefreshRate;

/// The five MVP screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Apply,
    Diagnostics,
    Help,
}

impl Screen {
    pub fn title(self) -> &'static str {
        match self {
            Screen::Home => "QUEST TUNER",
            Screen::Profiles => "PROFILES",
            Screen::Apply => "APPLY",
            Screen::Diagnostics => "DIAGNOSTICS",
            Screen::Help => "HELP",
        }
    }
}

/// What activating a focused item does. Kept separate from the visible label so
/// input handling is data-driven and testable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Navigate to another screen.
    Go(Screen),
    /// Select a built-in profile by store index, then preview its plan.
    SelectProfile(usize),
    /// Cycle the "Custom" profile's rate among the supported values.
    CycleCustomRate,
    /// Run the currently previewed apply plan.
    ConfirmApply,
    /// Re-read the current property value.
    RefreshRead,
    /// Go back to Home.
    Back,
}

/// A focusable menu item: a label, the action it fires, and whether it is
/// currently enabled (disabled items render dimmed and are skipped by focus).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub action: Action,
    pub enabled: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            action,
            enabled: true,
        }
    }

    pub fn disabled(label: impl Into<String>, action: Action) -> Self {
        Self {
            label: label.into(),
            action,
            enabled: false,
        }
    }
}

/// A non-interactive body line with a semantic style for colouring.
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
    pub fn normal(t: impl Into<String>) -> Self {
        Self { text: t.into(), style: LineStyle::Normal }
    }
    pub fn dim(t: impl Into<String>) -> Self {
        Self { text: t.into(), style: LineStyle::Dim }
    }
    pub fn ok(t: impl Into<String>) -> Self {
        Self { text: t.into(), style: LineStyle::Ok }
    }
    pub fn warn(t: impl Into<String>) -> Self {
        Self { text: t.into(), style: LineStyle::Warn }
    }
    pub fn accent(t: impl Into<String>) -> Self {
        Self { text: t.into(), style: LineStyle::Accent }
    }
}

/// Everything the renderer needs for one frame, with no pixel knowledge. The
/// UI builds this; tests assert on it directly without rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewModel {
    pub title: String,
    pub body: Vec<BodyLine>,
    pub items: Vec<MenuItem>,
    pub focus: usize,
}

/// Helper for labelling a rate in menus.
pub(crate) fn rate_label(rate: Option<RefreshRate>) -> String {
    match rate {
        Some(r) => r.label().to_string(),
        None => "— not set —".to_string(),
    }
}
