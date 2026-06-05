//! Android entry point and platform glue.
//!
//! `android_main` is the NativeActivity entry (no Kotlin business logic). It
//! builds a winit event loop bound to the `AndroidApp`, owns a `softbuffer`
//! framebuffer, and forwards translated input into the platform-free
//! [`quest_ui::AppState`]. All domain logic lives in the library crates.

// Everything here is Android-only; on the host the crate is an empty cdylib so
// the workspace still builds and `cargo test` runs the library crates.
#![cfg(target_os = "android")]

use std::num::NonZeroU32;
use std::rc::Rc;

use android_activity::AndroidApp;
use tracing::{error, info};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::window::{Window, WindowId};

use quest_android::AndroidExecutor;
use quest_ui::{AppState, UiInput};

/// NativeActivity entry. Named `android_main` per `android-activity`.
#[no_mangle]
fn android_main(app: AndroidApp) {
    quest_telemetry::init();
    info!("quest-tuner starting");

    let data_dir = app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp/quest-tuner"));

    let state = AppState::new(Box::new(AndroidExecutor::default()), data_dir);

    let event_loop = match EventLoop::builder().with_android_app(app).build() {
        Ok(el) => el,
        Err(e) => {
            error!("failed to build event loop: {e}");
            return;
        }
    };

    let mut handler = QuestApp::new(state);
    if let Err(e) = event_loop.run_app(&mut handler) {
        error!("event loop exited with error: {e}");
    }
}

/// Holds the window + softbuffer surface, created on resume and dropped on
/// suspend (the Android window is only valid between those events).
struct Gfx {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct QuestApp {
    state: AppState,
    gfx: Option<Gfx>,
}

impl QuestApp {
    fn new(state: AppState) -> Self {
        Self { state, gfx: None }
    }

    fn redraw(&mut self) {
        let Some(gfx) = self.gfx.as_mut() else { return };
        let size = gfx.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return;
        };
        if let Err(e) = gfx.surface.resize(width, height) {
            error!("surface resize failed: {e}");
            return;
        }
        let mut buffer = match gfx.surface.buffer_mut() {
            Ok(b) => b,
            Err(e) => {
                error!("surface buffer_mut failed: {e}");
                return;
            }
        };
        self.state
            .render(&mut buffer, size.width as usize, size.height as usize);
        if let Err(e) = buffer.present() {
            error!("present failed: {e}");
        }
    }

    fn feed(&mut self, input: UiInput) {
        if self.state.handle(input) {
            if let Some(gfx) = &self.gfx {
                gfx.window.request_redraw();
            }
        }
    }
}

impl ApplicationHandler for QuestApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.state.on_resume();
        let attrs = Window::default_attributes().with_title("Quest Tuner");
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                error!("create_window failed: {e}");
                return;
            }
        };
        let context = match softbuffer::Context::new(window.clone()) {
            Ok(c) => c,
            Err(e) => {
                error!("softbuffer context failed: {e}");
                return;
            }
        };
        let surface = match softbuffer::Surface::new(&context, window.clone()) {
            Ok(s) => s,
            Err(e) => {
                error!("softbuffer surface failed: {e}");
                return;
            }
        };
        self.state.on_init_window();
        self.gfx = Some(Gfx { window, surface });
        self.redraw();
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.state.on_pause();
        self.gfx = None; // window handle is no longer valid
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                if let Some(input) = map_key(&logical_key) {
                    self.feed(input);
                }
            }
            WindowEvent::Touch(touch) if touch.phase == TouchPhase::Started => {
                let size = self
                    .gfx
                    .as_ref()
                    .map(|g| g.window.inner_size())
                    .unwrap_or_default();
                if size.width > 0 && size.height > 0 {
                    let redraw = self.state.pointer_press(
                        touch.location.x as i32,
                        touch.location.y as i32,
                        size.width as usize,
                        size.height as usize,
                    );
                    if redraw {
                        if let Some(gfx) = &self.gfx {
                            gfx.window.request_redraw();
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Map keyboard/D-pad keys to UI inputs (useful in the emulator and with a BT
/// keyboard; the controller ray uses touch/pointer instead).
fn map_key(key: &Key) -> Option<UiInput> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(UiInput::Up),
        Key::Named(NamedKey::ArrowDown) => Some(UiInput::Down),
        Key::Named(NamedKey::Enter | NamedKey::Space | NamedKey::Select) => Some(UiInput::Select),
        Key::Named(NamedKey::GoBack | NamedKey::Escape | NamedKey::Backspace) => {
            Some(UiInput::Back)
        }
        _ => None,
    }
}
