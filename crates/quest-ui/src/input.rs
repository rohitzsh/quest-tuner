/// Device-agnostic UI input. `app-main` translates Quest controller / touch /
/// keyboard events into these so the UI logic never sees platform events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiInput {
    /// Move focus to the previous item.
    Up,
    /// Move focus to the next item.
    Down,
    /// Activate the focused item.
    Select,
    /// Go back / up one level (to Home).
    Back,
}
