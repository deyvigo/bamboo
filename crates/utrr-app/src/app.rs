use std::io::Write;
use std::sync::Arc;

use utrr_input::{Key, Modifiers};
use utrr_pty::{Pty, SpawnOptions};
use utrr_render::{Renderer, Rgb};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, Ime, KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::{Key as WinitKey, ModifiersState, NamedKey},
    window::{Window, WindowId},
};

/// Default background color (`#1a1b26`). It will come from the config in a later increment.
const DEFAULT_BACKGROUND: Rgb = Rgb::from_hex(0x1a1b26);

/// Initial window size in logical pixels.
const INITIAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);

/// Set to `1` to copy the shell output to stdout. Temporary aid until the text grid exists.
const DUMP_PTY_VAR: &str = "UTRR_DUMP_PTY";

/// Events sent to the event loop from other threads.
#[derive(Debug)]
pub enum UserEvent {
    /// The shell closed its terminal.
    ShellExited,
}

struct Gui {
    window: Arc<Window>,
    renderer: Renderer,
    pty: Pty,
    modifiers: ModifiersState,
}

impl Gui {
    fn new(event_loop: &ActiveEventLoop, proxy: EventLoopProxy<UserEvent>) -> anyhow::Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("uTrr")
            .with_inner_size(INITIAL_SIZE);
        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = window.inner_size();
        tracing::info!(
            width = size.width,
            height = size.height,
            scale_factor = window.scale_factor(),
            "window created"
        );
        let renderer = Renderer::new(Arc::clone(&window), size.width, size.height)?;

        let dump = std::env::var_os(DUMP_PTY_VAR).is_some_and(|value| value == "1");
        let options = SpawnOptions::default_shell();
        let pty = Pty::spawn(
            &options,
            move |bytes| {
                if dump {
                    let mut stdout = std::io::stdout().lock();
                    let _ = stdout.write_all(bytes).and_then(|()| stdout.flush());
                }
            },
            move || {
                // The event loop may already be gone when the window was closed first.
                let _ = proxy.send_event(UserEvent::ShellExited);
            },
        )?;
        tracing::info!(shell = ?options.program, pid = pty.pid(), "shell started");

        // Lets the system deliver composed text (dead keys, CJK) as `Ime::Commit`.
        window.set_ime_allowed(true);

        Ok(Self {
            window,
            renderer,
            pty,
            modifiers: ModifiersState::empty(),
        })
    }

    /// Reconfigures the surface from the window's current physical size.
    fn sync_size(&mut self) {
        let size = self.window.inner_size();
        self.renderer.resize(size.width, size.height);
        self.window.request_redraw();
    }

    fn write_to_shell(&self, bytes: &[u8]) {
        if let Err(error) = self.pty.write_all(bytes) {
            tracing::warn!(%error, "failed to write to the shell");
        }
    }

    fn handle_key(&self, event: &KeyEvent) {
        let mods = Modifiers {
            shift: self.modifiers.shift_key(),
            alt: self.modifiers.alt_key(),
            ctrl: self.modifiers.control_key(),
            logo: self.modifiers.super_key(),
        };
        let Some(key) = translate_key(event, mods) else {
            return;
        };
        if let Some(bytes) = utrr_input::encode(key, mods) {
            self.write_to_shell(&bytes);
        }
    }
}

/// Converts a winit key event into the windowing-independent key type.
fn translate_key(event: &KeyEvent, mods: Modifiers) -> Option<Key<'_>> {
    Some(match &event.logical_key {
        WinitKey::Named(NamedKey::Enter) => Key::Enter,
        WinitKey::Named(NamedKey::Backspace) => Key::Backspace,
        WinitKey::Named(NamedKey::Tab) => Key::Tab,
        WinitKey::Named(NamedKey::Escape) => Key::Escape,
        WinitKey::Named(NamedKey::ArrowUp) => Key::ArrowUp,
        WinitKey::Named(NamedKey::ArrowDown) => Key::ArrowDown,
        WinitKey::Named(NamedKey::ArrowLeft) => Key::ArrowLeft,
        WinitKey::Named(NamedKey::ArrowRight) => Key::ArrowRight,
        WinitKey::Named(NamedKey::Space) => Key::Text(" "),
        // With `ctrl` held, macOS may already report a control character as the text,
        // so the logical key is the reliable source.
        WinitKey::Character(text) if mods.ctrl => Key::Text(text.as_str()),
        // Otherwise the text already reflects layout, shift and dead keys.
        WinitKey::Character(_) => Key::Text(event.text.as_deref()?),
        _ => return None,
    })
}

/// Application state driven by the winit event loop.
pub struct App {
    proxy: EventLoopProxy<UserEvent>,
    gui: Option<Gui>,
    error: Option<anyhow::Error>,
}

impl App {
    pub fn new(proxy: EventLoopProxy<UserEvent>) -> Self {
        Self {
            proxy,
            gui: None,
            error: None,
        }
    }

    /// Returns the error that stopped the application, if any.
    pub fn into_result(self) -> anyhow::Result<()> {
        self.error.map_or(Ok(()), Err)
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gui.is_some() {
            return;
        }
        match Gui::new(event_loop, self.proxy.clone()) {
            Ok(gui) => self.gui = Some(gui),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            // Closing the window when the shell exits is H1.4.
            UserEvent::ShellExited => tracing::info!("shell exited"),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(gui) = self.gui.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) => gui.sync_size(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                tracing::info!(scale_factor, "scale factor changed");
                gui.sync_size();
            }
            WindowEvent::Occluded(false) => gui.window.request_redraw(),
            WindowEvent::ModifiersChanged(modifiers) => gui.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                gui.handle_key(&event);
            }
            WindowEvent::Ime(Ime::Commit(text)) => gui.write_to_shell(text.as_bytes()),
            WindowEvent::RedrawRequested => {
                gui.window.pre_present_notify();
                gui.renderer.render(DEFAULT_BACKGROUND);
            }
            _ => {}
        }
    }
}
