//! Platform-free UI layer: app state, navigation, and software framebuffer renderer.

mod font;
mod input;
mod render;
mod screen;
mod theme;

use std::path::PathBuf;

use tracing::info;

use quest_core::{
    validate_plan, ApplyOutcome, ApplyPlan, ApplyResult, Capability, CommandExecutor, DeviceState,
    RefreshRate, PROP_DEFS,
};
use quest_profiles::ProfileStore;
use quest_telemetry::{self as telemetry, OpRecord};

pub use input::UiInput;
pub use screen::{Action, BodyLine, LineStyle, MenuItem, Screen, ViewModel};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct AppState {
    executor: Box<dyn CommandExecutor>,
    store: ProfileStore,
    device: DeviceState,
    screen: Screen,
    focus: usize,
    pending_plan: Option<ApplyPlan>,
    data_dir: PathBuf,
    dirty: bool,
}

impl AppState {
    pub fn new(executor: Box<dyn CommandExecutor>, data_dir: PathBuf) -> Self {
        let store = ProfileStore::load(&data_dir).unwrap_or_default();
        let selected_rate = store
            .selected_profile()
            .and_then(|p| p.refresh_rate)
            .or(Some(RefreshRate::Hz90));
        let device = DeviceState {
            selected_refresh_rate: selected_rate,
            ..DeviceState::default()
        };
        let mut app = Self {
            executor,
            store,
            device,
            screen: Screen::Home,
            focus: 0,
            pending_plan: None,
            data_dir,
            dirty: true,
        };
        app.detect_capability();
        app.read_all_props();
        app
    }

    // ── capability / reads ──────────────────────────────────────────────────

    fn detect_capability(&mut self) {
        let cap = self.executor.detect_capability();
        self.device.developer_mode_hint = matches!(cap, Capability::CompanionRequired);
        self.device.capability = cap;
        info!(?cap, backend = self.executor.backend_id(), "capability detected");
        self.dirty = true;
    }

    /// Read every allowed prop and update `device.current_props`.
    fn read_all_props(&mut self) {
        if !self.device.capability.can_read() {
            return;
        }
        for def in PROP_DEFS {
            let result = self.executor.read_prop(def.name);
            self.device
                .current_props
                .insert(def.name.to_string(), result.unwrap_or_default());
        }
        // Sync the typed refresh rate from the prop map.
        if let Some(hz) = self.device.current_refresh_rate() {
            self.device.selected_refresh_rate = RefreshRate::from_u32(hz)
                .or(self.device.selected_refresh_rate);
        }
        self.dirty = true;
    }

    // ── accessors ───────────────────────────────────────────────────────────

    pub fn screen(&self) -> Screen { self.screen }
    pub fn device(&self) -> &DeviceState { &self.device }
    pub fn take_dirty(&mut self) -> bool { std::mem::take(&mut self.dirty) }

    // ── menu / body builders ────────────────────────────────────────────────

    fn menu(&self) -> Vec<MenuItem> {
        match self.screen {
            Screen::Home => vec![
                MenuItem::new("Choose profile", Action::Go(Screen::Profiles)),
                MenuItem::new("Apply selected", Action::Go(Screen::Apply)),
                MenuItem::new("Diagnostics", Action::Go(Screen::Diagnostics)),
                MenuItem::new("Help", Action::Go(Screen::Help)),
            ],
            Screen::Profiles => {
                let mut items: Vec<MenuItem> = self
                    .store
                    .profiles
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let rate_str = p
                            .refresh_rate
                            .map(|r| r.label().to_string())
                            .unwrap_or_else(|| "custom".into());
                        MenuItem::new(
                            format!("{}  ({})", p.name, rate_str),
                            Action::SelectProfile(i),
                        )
                    })
                    .collect();
                items.push(MenuItem::new("Back", Action::Back));
                items
            }
            Screen::Apply => {
                let can_apply = self.device.capability.can_apply();
                let mut items = Vec::new();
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
                MenuItem::new("Re-read all values", Action::RefreshRead),
                MenuItem::new("Back", Action::Back),
            ],
            Screen::Help => vec![MenuItem::new("Back", Action::Back)],
            // --- Edit prop screen ---
            Screen::EditProp { prop_index } => {
                let def = &PROP_DEFS[prop_index];
                let current = self.device.display_value(def.name);
                let choices = def.valid.choices();
                let mut items: Vec<MenuItem> = choices
                    .iter()
                    .map(|&v| {
                        let label = if v == current.as_str() {
                            format!("  {}  {} (current)", def.unit, v)
                        } else {
                            format!("  {}  {}", def.unit, v)
                        };
                        MenuItem::new(label.trim().to_string(), Action::SetPropValue {
                            prop_index,
                            value: v.to_string(),
                        })
                    })
                    .collect();
                items.push(MenuItem::new("Cancel", Action::Back));
                items
            }
        }
    }

    fn body(&self) -> Vec<BodyLine> {
        match self.screen {
            Screen::Home => self.home_body(),
            Screen::Profiles => vec![BodyLine::dim("Select a profile to preview its plan.")],
            Screen::Apply => self.apply_body(),
            Screen::Diagnostics => self.diagnostics_body(),
            Screen::Help => vec![
                BodyLine::normal("Refresh-rate writes use debug.oculus.refreshRate,"),
                BodyLine::dim("which Meta documents as an ADB shell operation."),
                BodyLine::dim("A standard APK may not have privilege to apply it."),
                BodyLine::warn("Changes may reset on reboot or app transitions."),
                BodyLine::dim("Sleep/wake the headset if a change doesn't show."),
            ],
            Screen::EditProp { prop_index } => {
                let def = &PROP_DEFS[prop_index];
                vec![
                    BodyLine::accent(def.description),
                    BodyLine::dim(format!("Default: {}", def.default_value)),
                    BodyLine::dim("Select a value to apply it to the Custom profile."),
                ]
            }
        }
    }

    fn home_body(&self) -> Vec<BodyLine> {
        let cap = self.device.capability;
        let profile = self
            .store
            .selected_profile()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "none".into());

        let mut lines = vec![
            BodyLine::dim(format!("Mode: {}   Profile: {}", cap.label(), profile)),
            BodyLine::normal("─── Current device values ───"),
        ];

        for def in PROP_DEFS {
            let val = self.device.display_value(def.name);
            let unit = if def.unit.is_empty() { String::new() } else { format!(" {}", def.unit) };
            lines.push(BodyLine::accent(format!(
                "  {:22}  {}{}",
                def.label, val, unit
            )));
        }

        if self.device.developer_mode_hint {
            lines.push(BodyLine::warn(
                "Reads work but writes denied — developer/privileged path required.",
            ));
        }
        lines
    }

    fn apply_body(&self) -> Vec<BodyLine> {
        let mut lines = Vec::new();
        match &self.pending_plan {
            None => lines.push(BodyLine::warn("No profile selected. Choose one first.")),
            Some(plan) => {
                lines.push(BodyLine::dim("Planned changes:"));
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
            let line = res.message.clone();
            match res.outcome {
                ApplyOutcome::Applied => lines.push(BodyLine::ok(line)),
                _ => lines.push(BodyLine::warn(line)),
            }
        }
        lines
    }

    fn diagnostics_body(&self) -> Vec<BodyLine> {
        let mut lines = vec![
            BodyLine::dim(format!("Version: {APP_VERSION}   Backend: {}", self.executor.backend_id())),
            BodyLine::normal(format!("Capability: {}", self.device.capability.label())),
            BodyLine::normal("─── All property values ───"),
        ];
        for def in PROP_DEFS {
            let val = self.device.display_value(def.name);
            let unit = if def.unit.is_empty() { String::new() } else { format!(" {}", def.unit) };
            lines.push(BodyLine::normal(format!("  {:22}  {}{}", def.label, val, unit)));
        }
        if let Some(op) = telemetry::last() {
            lines.push(BodyLine::dim(format!("Last cmd: {}", op.preview)));
            lines.push(BodyLine::dim(format!(
                "Exit: {}  ({} ms)",
                op.exit_code.map(|c| c.to_string()).unwrap_or_else(|| "n/a".into()),
                op.elapsed_ms
            )));
            if !op.stderr.is_empty() {
                lines.push(BodyLine::warn(format!("stderr: {}", truncate(&op.stderr, 60))));
            }
        }
        lines
    }

    pub fn view(&self) -> ViewModel {
        ViewModel {
            title: self.screen.title().to_string(),
            body: self.body(),
            items: self.menu(),
            focus: self.focus,
        }
    }

    // ── input ───────────────────────────────────────────────────────────────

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
        if n == 0 { return; }
        let mut idx = self.focus as i32;
        for _ in 0..n {
            idx = (idx + dir).rem_euclid(n as i32);
            if items[idx as usize].enabled { break; }
        }
        self.focus = idx as usize;
        self.dirty = true;
    }

    pub(crate) fn do_action(&mut self, action: Action) {
        match action {
            Action::Go(screen) => self.navigate(screen),
            Action::Back => {
                // EditProp goes back to Profiles, everything else to Home.
                let dest = match self.screen {
                    Screen::EditProp { .. } => Screen::Profiles,
                    _ => Screen::Home,
                };
                self.navigate(dest);
            }
            Action::SelectProfile(i) => {
                if let Some(p) = self.store.profiles.get(i).cloned() {
                    self.store.select(&p.name);
                    self.device.selected_refresh_rate = p.refresh_rate.or(Some(RefreshRate::Hz90));
                    let _ = self.store.save(&self.data_dir);
                    self.navigate(Screen::Apply);
                }
            }
            Action::ConfirmApply => self.confirm_apply(),
            Action::RefreshRead => {
                self.read_all_props();
            }
            Action::SetPropValue { prop_index, value } => {
                // Write override into the Custom profile (or create a Custom
                // override for the current profile). Then rebuild the plan and
                // navigate to Apply.
                let prop_name = PROP_DEFS[prop_index].name;
                // Ensure a "Custom" profile exists or use the existing Custom one.
                let custom_idx = self
                    .store
                    .profiles
                    .iter()
                    .position(|p| p.name == "Custom");
                if let Some(idx) = custom_idx {
                    self.store.profiles[idx]
                        .overrides
                        .insert(prop_name.to_string(), value.clone());
                    self.store.select("Custom");
                    self.device.selected_refresh_rate = self.store.profiles[idx]
                        .refresh_rate
                        .or(Some(RefreshRate::Hz90));
                    let _ = self.store.save(&self.data_dir);
                }
                self.navigate(Screen::Apply);
            }
        }
    }

    fn navigate(&mut self, screen: Screen) {
        self.screen = screen;
        self.focus = 0;
        if screen == Screen::Apply {
            self.build_plan();
        }
        if screen == Screen::Diagnostics {
            self.read_all_props();
        }
        let items = self.menu();
        if items.first().map(|i| !i.enabled).unwrap_or(false) {
            self.move_focus(&items, 1);
        }
        self.dirty = true;
    }

    fn build_plan(&mut self) {
        self.pending_plan = self.store.selected_profile().map(|p| {
            let overrides = p.all_overrides();
            ApplyPlan::for_overrides(overrides, self.device.capability.can_apply())
        });
    }

    fn confirm_apply(&mut self) {
        let Some(plan) = self.pending_plan.clone() else { return };

        if validate_plan(&plan).is_err() {
            self.device.last_apply_result = Some(ApplyResult {
                outcome: ApplyOutcome::Failed,
                exit_code: None,
                message: "Plan failed safety validation.".into(),
            });
            self.dirty = true;
            return;
        }

        if !self.device.capability.can_apply() {
            self.device.last_apply_result = Some(ApplyResult {
                outcome: ApplyOutcome::NotAttempted,
                exit_code: None,
                message: "Execution unavailable in this mode.".into(),
            });
            self.dirty = true;
            return;
        }

        let mut outcome = ApplyOutcome::Applied;
        let mut exit_code = None;
        let mut message = "Applied.".to_string();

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
                    // Update the local prop value optimistically.
                    if let quest_core::PlannedCommand::SetProp { name, value } = cmd {
                        self.device.current_props.insert(name.clone(), Some(value.clone()));
                    }
                }
                Err(e) => {
                    outcome = ApplyOutcome::Failed;
                    message = e.to_string();
                    break;
                }
            }
        }

        self.device.last_apply_result = Some(ApplyResult { outcome, exit_code, message });
        self.dirty = true;
    }

    // ── lifecycle ───────────────────────────────────────────────────────────

    pub fn on_init_window(&mut self) { self.dirty = true; }
    pub fn on_terminate_window(&mut self) {}
    pub fn on_pause(&mut self) { let _ = self.store.save(&self.data_dir); }

    pub fn on_resume(&mut self) {
        self.detect_capability();
        self.read_all_props();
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

    pub fn tick(&mut self) {}

    pub fn render(&self, buffer: &mut [u32], width: usize, height: usize) {
        render::draw(&self.view(), buffer, width, height);
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}…", &s[..max]) }
}

// ── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use quest_core::{Capability, CommandResult, ExecError, PlannedCommand};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct FakeExec {
        cap: Capability,
        runs: Arc<AtomicUsize>,
        succeed: bool,
        prop_values: HashMap<String, String>,
    }
    impl FakeExec {
        fn new(cap: Capability, succeed: bool) -> (Self, Arc<AtomicUsize>) {
            let runs = Arc::new(AtomicUsize::new(0));
            let mut prop_values = HashMap::new();
            for def in PROP_DEFS {
                prop_values.insert(def.name.to_string(), def.default_value.to_string());
            }
            (Self { cap, runs: runs.clone(), succeed, prop_values }, runs)
        }
    }
    impl CommandExecutor for FakeExec {
        fn backend_id(&self) -> &'static str { "fake" }
        fn detect_capability(&self) -> Capability { self.cap }
        fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError> {
            if self.cap.can_read() {
                Ok(self.prop_values.get(name).cloned())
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

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir()
            .join(format!("quest-ui2-{tag}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        d
    }

    #[test]
    fn home_body_shows_all_props() {
        let (exec, _) = FakeExec::new(Capability::CompanionRequired, true);
        let app = AppState::new(Box::new(exec), tmp("home-props"));
        let body = app.body();
        // Every PropDef label should appear in the home body.
        for def in PROP_DEFS {
            assert!(
                body.iter().any(|l| l.text.contains(def.label)),
                "home body missing label for '{}'",
                def.label
            );
        }
    }

    #[test]
    fn read_only_disables_apply() {
        let (exec, runs) = FakeExec::new(Capability::ReadOnly, true);
        let mut app = AppState::new(Box::new(exec), tmp("ro"));
        app.navigate(Screen::Apply);
        assert!(app.view().items.iter().any(|i| !i.enabled));
        app.confirm_apply();
        assert_eq!(runs.load(Ordering::SeqCst), 0);
        assert_eq!(
            app.device.last_apply_result.as_ref().unwrap().outcome,
            ApplyOutcome::NotAttempted
        );
    }

    #[test]
    fn privileged_apply_runs_all_profile_commands() {
        let (exec, runs) = FakeExec::new(Capability::PrivilegedOnDevice, true);
        let mut app = AppState::new(Box::new(exec), tmp("priv"));
        // Select "Performance" profile (index 2) — it has ~7 overrides.
        app.do_action(Action::SelectProfile(2));
        assert_eq!(app.screen, Screen::Apply);
        app.confirm_apply();
        let cmd_count = app.pending_plan.as_ref().map(|p| p.commands.len()).unwrap_or(0);
        assert!(runs.load(Ordering::SeqCst) >= cmd_count);
        assert_eq!(app.device.last_apply_result.as_ref().unwrap().outcome, ApplyOutcome::Applied);
    }

    #[test]
    fn rejected_apply_is_recorded() {
        let (exec, _) = FakeExec::new(Capability::PrivilegedOnDevice, false);
        let mut app = AppState::new(Box::new(exec), tmp("rej"));
        app.do_action(Action::SelectProfile(0));
        app.confirm_apply();
        assert_eq!(
            app.device.last_apply_result.as_ref().unwrap().outcome,
            ApplyOutcome::Rejected
        );
    }

    #[test]
    fn all_props_read_on_init() {
        let (exec, _) = FakeExec::new(Capability::CompanionRequired, true);
        let app = AppState::new(Box::new(exec), tmp("readall"));
        for def in PROP_DEFS {
            assert!(
                app.device.current_props.contains_key(def.name),
                "missing prop read for {}",
                def.name
            );
        }
    }

    #[test]
    fn diagnostics_shows_all_props() {
        let (exec, _) = FakeExec::new(Capability::CompanionRequired, true);
        let mut app = AppState::new(Box::new(exec), tmp("diag"));
        app.navigate(Screen::Diagnostics);
        let body = app.body();
        for def in PROP_DEFS {
            assert!(
                body.iter().any(|l| l.text.contains(def.label)),
                "diagnostics missing '{}'",
                def.label
            );
        }
    }

    #[test]
    fn renders_without_panicking() {
        let (exec, _) = FakeExec::new(Capability::CompanionRequired, true);
        let app = AppState::new(Box::new(exec), tmp("render"));
        let (w, h) = (400usize, 300usize);
        let mut buf = vec![0u32; w * h];
        app.render(&mut buf, w, h);
        assert!(buf.iter().any(|&p| p != 0));
    }
}
