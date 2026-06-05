//! The platform-free UI layer: app state, navigation, and a CPU framebuffer
//! renderer. `app-main` injects a [`CommandExecutor`] and feeds [`UiInput`]
//! events; everything here runs under `cargo test` on the host.

mod font;
mod input;
mod render;
mod screen;
mod theme;

use std::path::PathBuf;

use tracing::info;

use quest_core::{
    validate_plan, ApplyOutcome, ApplyPlan, ApplyResult, Capability, CommandExecutor, DeviceState,
    RefreshRate,
};
use quest_profiles::ProfileStore;
use quest_telemetry::{self as telemetry, OpRecord};

pub use input::UiInput;
pub use screen::{Action, BodyLine, LineStyle, MenuItem, Screen, ViewModel};

const REFRESH_PROP: &str = "debug.oculus.refreshRate";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The whole application state. Owns the executor, the profile store, and the
/// derived device state, and produces a [`ViewModel`] per frame.
pub struct AppState {
    executor: Box<dyn CommandExecutor>,
    store: ProfileStore,
    device: DeviceState,
    screen: Screen,
    focus: usize,
    /// Rate used by the "Custom" profile; cycled in the Profiles screen.
    custom_rate: RefreshRate,
    /// The plan currently previewed on the Apply screen.
    pending_plan: Option<ApplyPlan>,
    data_dir: PathBuf,
    dirty: bool,
}

impl AppState {
    /// Construct with an injected executor and the app's writable data dir.
    pub fn new(executor: Box<dyn CommandExecutor>, data_dir: PathBuf) -> Self {
        let store = ProfileStore::load(&data_dir).unwrap_or_default();
        let device = DeviceState {
            selected_refresh_rate: store
                .selected_profile()
                .and_then(|p| p.refresh_rate)
                .or(Some(RefreshRate::Hz90)),
            ..DeviceState::default()
        };

        let mut app = Self {
            executor,
            store,
            device,
            screen: Screen::Home,
            focus: 0,
            custom_rate: RefreshRate::Hz120,
            pending_plan: None,
            data_dir,
            dirty: true,
        };
        app.detect_capability();
        app.refresh_read();
        app
    }

    // ---- capability / reads -------------------------------------------------

    fn detect_capability(&mut self) {
        let cap = self.executor.detect_capability();
        // If we can read but not write, hint that developer mode / a privileged
        // path may be required to actually apply changes.
        self.device.developer_mode_hint = matches!(cap, Capability::CompanionRequired);
        self.device.capability = cap;
        info!(?cap, backend = self.executor.backend_id(), "capability detected");
        self.dirty = true;
    }

    fn refresh_read(&mut self) {
        if !self.device.capability.can_read() {
            return;
        }
        match self.executor.read_prop(REFRESH_PROP) {
            Ok(Some(val)) => {
                self.device.current_refresh_rate = val.trim().parse().ok();
            }
            Ok(None) => self.device.current_refresh_rate = None,
            Err(e) => info!("read failed: {e}"),
        }
        self.dirty = true;
    }

    // ---- accessors (used by app-main and tests) -----------------------------

    pub fn screen(&self) -> Screen {
        self.screen
    }
    pub fn device(&self) -> &DeviceState {
        &self.device
    }
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// The selected rate, honouring the Custom profile's chosen value.
    fn effective_selected_rate(&self) -> Option<RefreshRate> {
        self.device.selected_refresh_rate
    }

    // ---- menus & body -------------------------------------------------------

    /// Build the focusable items for the current screen.
    fn menu(&self) -> Vec<MenuItem> {
        match self.screen {
            Screen::Home => vec![
                MenuItem::new("Choose profile", Action::Go(Screen::Profiles)),
                MenuItem::new("Apply selected", Action::Go(Screen::Apply)),
                MenuItem::new("Diagnostics", Action::Go(Screen::Diagnostics)),
                MenuItem::new("Help", Action::Go(Screen::Help)),
            ],
            Screen::Profiles => {
                let mut items = Vec::new();
                for (i, p) in self.store.profiles.iter().enumerate() {
                    let rate = if p.refresh_rate.is_none() {
                        Some(self.custom_rate)
                    } else {
                        p.refresh_rate
                    };
                    items.push(MenuItem::new(
                        format!("{}  ({})", p.name, screen::rate_label(rate)),
                        Action::SelectProfile(i),
                    ));
                }
                items.push(MenuItem::new(
                    format!("Change Custom rate  ->  {}", self.custom_rate.label()),
                    Action::CycleCustomRate,
                ));
                items.push(MenuItem::new("Back", Action::Back));
                items
            }
            Screen::Apply => {
                let mut items = Vec::new();
                let can_apply = self.device.capability.can_apply();
                if self.pending_plan.is_some() {
                    if can_apply {
                        items.push(MenuItem::new("Confirm apply", Action::ConfirmApply));
                    } else {
                        items.push(MenuItem::disabled(
                            "Apply unavailable in this mode",
                            Action::ConfirmApply,
                        ));
                    }
                }
                items.push(MenuItem::new("Back", Action::Back));
                items
            }
            Screen::Diagnostics => vec![
                MenuItem::new("Re-read current value", Action::RefreshRead),
                MenuItem::new("Back", Action::Back),
            ],
            Screen::Help => vec![MenuItem::new("Back", Action::Back)],
        }
    }

    /// Build the non-interactive body lines for the current screen.
    fn body(&self) -> Vec<BodyLine> {
        match self.screen {
            Screen::Home => {
                let cap = self.device.capability;
                let current = self
                    .device
                    .current_refresh_rate
                    .map(|v| format!("{v} Hz"))
                    .unwrap_or_else(|| "unknown".into());
                let selected = self
                    .effective_selected_rate()
                    .map(|r| r.label().to_string())
                    .unwrap_or_else(|| "none".into());
                let profile = self
                    .store
                    .selected_profile()
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "none".into());
                vec![
                    BodyLine::dim(format!("Mode: {}", cap.label())),
                    BodyLine::normal(format!("Profile: {profile}")),
                    BodyLine::normal(format!("Selected: {selected}")),
                    BodyLine::accent(format!("Current: {current}")),
                ]
            }
            Screen::Profiles => vec![BodyLine::dim("Pick a profile to preview its apply plan.")],
            Screen::Apply => self.apply_body(),
            Screen::Diagnostics => self.diagnostics_body(),
            Screen::Help => vec![
                BodyLine::normal("This is a settings utility, not a game."),
                BodyLine::dim("Refresh-rate writes use debug.oculus.refreshRate,"),
                BodyLine::dim("which Meta documents as an ADB shell operation."),
                BodyLine::dim("A standard install may lack privilege to apply it,"),
                BodyLine::dim("so the app degrades to preview-only when needed."),
                BodyLine::warn("Changes may be session-only and reset on reboot."),
                BodyLine::dim("Sleep/wake the headset if a change does not show."),
            ],
        }
    }

    fn apply_body(&self) -> Vec<BodyLine> {
        let mut lines = Vec::new();
        match &self.pending_plan {
            None => lines.push(BodyLine::warn("No rate selected. Choose a profile first.")),
            Some(plan) => {
                lines.push(BodyLine::normal(format!(
                    "Target: {}",
                    plan.target.label()
                )));
                lines.push(BodyLine::dim("Planned action (not executed yet):"));
                for p in plan.previews() {
                    lines.push(BodyLine::accent(format!("  {p}")));
                }
                for w in &plan.warnings {
                    lines.push(BodyLine::warn(format!("! {}", w.message())));
                }
            }
        }
        if let Some(res) = &self.device.last_apply_result {
            lines.push(BodyLine::dim("Last result:"));
            let line = format!("{} -> {}", res.target.label(), res.message);
            match res.outcome {
                ApplyOutcome::Applied => lines.push(BodyLine::ok(line)),
                _ => lines.push(BodyLine::warn(line)),
            }
        }
        lines
    }

    fn diagnostics_body(&self) -> Vec<BodyLine> {
        let mut lines = vec![
            BodyLine::dim(format!("App version: {APP_VERSION}")),
            BodyLine::dim(format!("Backend: {}", self.executor.backend_id())),
            BodyLine::normal(format!("Capability: {}", self.device.capability.label())),
            BodyLine::normal(format!(
                "Current {REFRESH_PROP}: {}",
                self.device
                    .current_refresh_rate
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unreadable".into())
            )),
        ];
        match telemetry::last() {
            Some(op) => {
                lines.push(BodyLine::dim(format!("Last cmd: {}", op.preview)));
                lines.push(BodyLine::dim(format!(
                    "Exit: {}  ({} ms)",
                    op.exit_code.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into()),
                    op.elapsed_ms
                )));
                if !op.stderr.is_empty() {
                    lines.push(BodyLine::warn(format!("stderr: {}", truncate(&op.stderr, 48))));
                }
            }
            None => lines.push(BodyLine::dim("No commands run yet.")),
        }
        if self.device.developer_mode_hint {
            lines.push(BodyLine::warn(
                "Reads work but writes are denied — developer/privileged path may be required.",
            ));
        }
        lines
    }

    /// The render-ready model for the current frame.
    pub fn view(&self) -> ViewModel {
        ViewModel {
            title: self.screen.title().to_string(),
            body: self.body(),
            items: self.menu(),
            focus: self.focus,
        }
    }

    // ---- input --------------------------------------------------------------

    /// Handle one input event. Returns whether the frame should be redrawn.
    pub fn handle(&mut self, input: UiInput) -> bool {
        let items = self.menu();
        match input {
            UiInput::Up => self.move_focus(&items, -1),
            UiInput::Down => self.move_focus(&items, 1),
            UiInput::Back => self.do_action(Action::Back),
            UiInput::Select => {
                if let Some(item) = items.get(self.focus) {
                    if item.enabled {
                        let action = item.action.clone();
                        self.do_action(action);
                    }
                }
            }
        }
        self.dirty
    }

    /// Handle a pointer/trigger press at framebuffer pixel `(x, y)`. The Quest
    /// controller ray + trigger maps here. If it lands on an enabled item, that
    /// item is focused and activated. Returns whether a redraw is needed.
    pub fn pointer_press(&mut self, x: i32, y: i32, width: usize, height: usize) -> bool {
        let items = self.menu();
        if let Some(i) = render::hit_test(items.len(), x, y, width, height) {
            self.focus = i;
            if items[i].enabled {
                let action = items[i].action.clone();
                self.do_action(action);
            }
            self.dirty = true;
        }
        self.dirty
    }

    fn move_focus(&mut self, items: &[MenuItem], dir: i32) {
        let n = items.len();
        if n == 0 {
            return;
        }
        let mut idx = self.focus as i32;
        for _ in 0..n {
            idx = (idx + dir).rem_euclid(n as i32);
            if items[idx as usize].enabled {
                break;
            }
        }
        self.focus = idx as usize;
        self.dirty = true;
    }

    fn do_action(&mut self, action: Action) {
        match action {
            Action::Go(screen) => self.navigate(screen),
            Action::Back => self.navigate(Screen::Home),
            Action::SelectProfile(i) => {
                if let Some(p) = self.store.profiles.get(i).cloned() {
                    self.store.select(&p.name);
                    let rate = p.refresh_rate.unwrap_or(self.custom_rate);
                    self.device.selected_refresh_rate = Some(rate);
                    let _ = self.store.save(&self.data_dir);
                    self.navigate(Screen::Apply);
                }
            }
            Action::CycleCustomRate => {
                self.custom_rate = cycle_rate(self.custom_rate);
                // If the Custom profile is the active selection, follow it.
                if self.store.selected_profile().map(|p| p.refresh_rate.is_none()) == Some(true) {
                    self.device.selected_refresh_rate = Some(self.custom_rate);
                }
                self.dirty = true;
            }
            Action::ConfirmApply => self.confirm_apply(),
            Action::RefreshRead => self.refresh_read(),
        }
    }

    fn navigate(&mut self, screen: Screen) {
        self.screen = screen;
        self.focus = 0;
        match screen {
            Screen::Apply => self.build_plan(),
            Screen::Diagnostics => self.refresh_read(),
            _ => {}
        }
        // Land focus on the first enabled item.
        let items = self.menu();
        if items.first().map(|i| !i.enabled).unwrap_or(false) {
            self.move_focus(&items, 1);
        }
        self.dirty = true;
    }

    fn build_plan(&mut self) {
        self.pending_plan = self
            .effective_selected_rate()
            .map(|rate| ApplyPlan::for_rate(rate, self.device.capability.can_apply()));
    }

    fn confirm_apply(&mut self) {
        let Some(plan) = self.pending_plan.clone() else {
            return;
        };
        let target = plan.target;

        if validate_plan(&plan).is_err() {
            self.device.last_apply_result = Some(ApplyResult {
                target,
                outcome: ApplyOutcome::Failed,
                exit_code: None,
                message: "Plan failed safety validation.".into(),
            });
            self.dirty = true;
            return;
        }

        if !self.device.capability.can_apply() {
            self.device.last_apply_result = Some(ApplyResult {
                target,
                outcome: ApplyOutcome::NotAttempted,
                exit_code: None,
                message: "Execution unavailable in this mode.".into(),
            });
            self.dirty = true;
            return;
        }

        let mut outcome = ApplyOutcome::Applied;
        let mut exit_code = None;
        let mut message = String::from("Applied.");
        for cmd in &plan.commands {
            match self.executor.run(cmd) {
                Ok(res) => {
                    telemetry::record(OpRecord::from_result(self.executor.backend_id(), &res));
                    exit_code = res.exit_code;
                    if !res.succeeded() {
                        outcome = ApplyOutcome::Rejected;
                        message = if res.stderr.is_empty() {
                            "Device rejected the command.".into()
                        } else {
                            res.stderr.clone()
                        };
                        break;
                    }
                }
                Err(e) => {
                    outcome = ApplyOutcome::Failed;
                    message = e.to_string();
                    break;
                }
            }
        }

        if matches!(outcome, ApplyOutcome::Applied) {
            self.device.current_refresh_rate = Some(target.as_u32());
        }
        self.device.last_apply_result = Some(ApplyResult {
            target,
            outcome,
            exit_code,
            message,
        });
        self.dirty = true;
    }

    // ---- lifecycle ----------------------------------------------------------

    pub fn on_init_window(&mut self) {
        self.dirty = true;
    }
    pub fn on_terminate_window(&mut self) {}
    pub fn on_pause(&mut self) {
        let _ = self.store.save(&self.data_dir);
    }

    /// On resume, re-detect capability and honour any reapply-on-resume profile.
    pub fn on_resume(&mut self) {
        self.detect_capability();
        self.refresh_read();
        let reapply = self
            .store
            .selected_profile()
            .map(|p| p.reapply_on_resume)
            .unwrap_or(false);
        if reapply && self.device.capability.can_apply() {
            self.build_plan();
            self.confirm_apply();
        }
    }

    /// Per-frame tick. Nothing time-based yet; placeholder for animations.
    pub fn tick(&mut self) {}

    /// Render the current frame into an ARGB `u32` buffer.
    pub fn render(&self, buffer: &mut [u32], width: usize, height: usize) {
        render::draw(&self.view(), buffer, width, height);
    }
}

fn cycle_rate(rate: RefreshRate) -> RefreshRate {
    match rate {
        RefreshRate::Hz72 => RefreshRate::Hz90,
        RefreshRate::Hz90 => RefreshRate::Hz120,
        RefreshRate::Hz120 => RefreshRate::Hz72,
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quest_core::{Capability, CommandResult, ExecError, PlannedCommand};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A configurable fake executor for driving AppState in tests.
    struct FakeExec {
        cap: Capability,
        runs: Arc<AtomicUsize>,
        succeed: bool,
    }
    impl FakeExec {
        fn new(cap: Capability, succeed: bool) -> (Self, Arc<AtomicUsize>) {
            let runs = Arc::new(AtomicUsize::new(0));
            (
                Self {
                    cap,
                    runs: runs.clone(),
                    succeed,
                },
                runs,
            )
        }
    }
    impl CommandExecutor for FakeExec {
        fn backend_id(&self) -> &'static str {
            "fake"
        }
        fn detect_capability(&self) -> Capability {
            self.cap
        }
        fn read_prop(&self, _name: &str) -> Result<Option<String>, ExecError> {
            if self.cap.can_read() {
                Ok(Some("90".into()))
            } else {
                Err(ExecError::ReadUnsupported)
            }
        }
        fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
            cmd.validate()?;
            self.runs.fetch_add(1, Ordering::SeqCst);
            Ok(CommandResult {
                class: cmd.class(),
                preview: cmd.preview(),
                exit_code: Some(if self.succeed { 0 } else { 13 }),
                stdout: String::new(),
                stderr: if self.succeed { String::new() } else { "denied".into() },
                elapsed_ms: 1,
            })
        }
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quest-ui-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        d
    }

    #[test]
    fn read_only_disables_apply() {
        let (exec, runs) = FakeExec::new(Capability::ReadOnly, true);
        let mut app = AppState::new(Box::new(exec), tmp_dir("ro"));
        app.navigate(Screen::Apply);
        let view = app.view();
        // The apply item must be present but disabled.
        assert!(view.items.iter().any(|i| !i.enabled));
        app.confirm_apply();
        assert_eq!(runs.load(Ordering::SeqCst), 0, "must not run in read-only mode");
        assert_eq!(
            app.device.last_apply_result.as_ref().unwrap().outcome,
            ApplyOutcome::NotAttempted
        );
    }

    #[test]
    fn privileged_apply_runs_and_succeeds() {
        let (exec, runs) = FakeExec::new(Capability::PrivilegedOnDevice, true);
        let mut app = AppState::new(Box::new(exec), tmp_dir("priv"));
        // Select the 120 Hz profile (index 2) then apply.
        app.do_action(Action::SelectProfile(2));
        assert_eq!(app.screen, Screen::Apply);
        app.confirm_apply();
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        let res = app.device.last_apply_result.as_ref().unwrap();
        assert_eq!(res.outcome, ApplyOutcome::Applied);
        assert_eq!(app.device.current_refresh_rate, Some(120));
    }

    #[test]
    fn rejected_apply_is_recorded_not_fatal() {
        let (exec, _runs) = FakeExec::new(Capability::PrivilegedOnDevice, false);
        let mut app = AppState::new(Box::new(exec), tmp_dir("rej"));
        app.do_action(Action::SelectProfile(0));
        app.confirm_apply();
        let res = app.device.last_apply_result.as_ref().unwrap();
        assert_eq!(res.outcome, ApplyOutcome::Rejected);
        assert_eq!(res.exit_code, Some(13));
    }

    #[test]
    fn custom_rate_cycles() {
        let (exec, _) = FakeExec::new(Capability::PrivilegedOnDevice, true);
        let mut app = AppState::new(Box::new(exec), tmp_dir("custom"));
        let start = app.custom_rate;
        app.do_action(Action::CycleCustomRate);
        assert_ne!(app.custom_rate, start);
    }

    #[test]
    fn focus_skips_disabled_items() {
        let (exec, _) = FakeExec::new(Capability::ReadOnly, true);
        let mut app = AppState::new(Box::new(exec), tmp_dir("focus"));
        app.navigate(Screen::Apply);
        // First item (apply) is disabled; focus should have moved to "Back".
        let items = app.menu();
        assert!(items[app.focus].enabled);
    }

    #[test]
    fn capability_modes_all_reachable() {
        for cap in [
            Capability::ReadOnly,
            Capability::CompanionRequired,
            Capability::PrivilegedOnDevice,
        ] {
            let (exec, _) = FakeExec::new(cap, true);
            let app = AppState::new(Box::new(exec), tmp_dir("modes"));
            assert_eq!(app.device.capability, cap);
        }
    }

    #[test]
    fn renders_without_panicking() {
        let (exec, _) = FakeExec::new(Capability::CompanionRequired, true);
        let app = AppState::new(Box::new(exec), tmp_dir("render"));
        let (w, h) = (320usize, 240usize);
        let mut buf = vec![0u32; w * h];
        app.render(&mut buf, w, h);
        // Something must have been drawn (not all-zero).
        assert!(buf.iter().any(|&p| p != 0));
    }
}
