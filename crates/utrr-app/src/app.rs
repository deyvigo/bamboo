use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use utrr_font::Font;
use utrr_input::{Key, Modifiers};
use utrr_pty::{Pty, Size, SpawnOptions};
use utrr_render::{GridSettings, Renderer, Rgb, grid_pixel_size, scaled_padding};
use utrr_term::{Processor, Terminal};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, Ime, KeyEvent, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoopProxy},
    keyboard::{Key as WinitKey, ModifiersState, NamedKey},
    window::{Window, WindowId},
};

/// Grid size. It becomes dynamic with the window size in H1.3.
const ROWS: usize = 24;
const COLS: usize = 80;

/// Default colors and font. They will come from the config in increment 4.
const BACKGROUND: Rgb = Rgb::from_hex(0x1a1b26);
const FOREGROUND: Rgb = Rgb::from_hex(0xc0caf5);
const CURSOR: Rgb = Rgb::from_hex(0xc0caf5);
const FONT_SIZE_PT: f32 = 14.0;
/// Horizontal and vertical window padding, in points.
const PADDING_PT: (f32, f32) = (8.0, 6.0);

/// Window size in logical pixels before the font is known; the grid resizes it right away.
const PROVISIONAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);

/// Events sent to the event loop from other threads.
#[derive(Debug)]
pub enum UserEvent {
    /// The shell wrote output and the screen needs redrawing.
    Output,
    /// The shell closed its terminal.
    ShellExited,
}

type SharedTerminal = Arc<Mutex<Terminal>>;

fn lock(terminal: &SharedTerminal) -> MutexGuard<'_, Terminal> {
    // A poisoned lock only means another thread panicked; the grid is still usable.
    terminal.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Gui {
    window: Arc<Window>,
    renderer: Renderer,
    terminal: SharedTerminal,
    /// Set while an `Output` event is queued, so output bursts wake the loop once.
    output_pending: Arc<AtomicBool>,
    pty: Pty,
    modifiers: ModifiersState,
}

impl Gui {
    fn new(event_loop: &ActiveEventLoop, proxy: EventLoopProxy<UserEvent>) -> anyhow::Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("uTrr")
            .with_inner_size(PROVISIONAL_SIZE);
        let window = Arc::new(event_loop.create_window(attributes)?);
        let scale_factor = window.scale_factor();

        // Size the window to fit the grid exactly, now that the cell size is known.
        let font = Font::load(FONT_SIZE_PT, scale_factor)?;
        let size = grid_size(&font, scale_factor);
        let size = window.request_inner_size(size).unwrap_or(size);
        tracing::info!(
            width = size.width,
            height = size.height,
            scale_factor,
            "window created"
        );

        let renderer = Renderer::new(
            Arc::clone(&window),
            size.width,
            size.height,
            font,
            GridSettings {
                rows: ROWS,
                cols: COLS,
                font_size_pt: FONT_SIZE_PT,
                scale_factor,
                padding_pt: PADDING_PT,
                background: BACKGROUND,
                foreground: FOREGROUND,
                cursor: CURSOR,
            },
        )?;

        let terminal: SharedTerminal = Arc::new(Mutex::new(Terminal::new(ROWS, COLS)));
        let output_pending = Arc::new(AtomicBool::new(false));
        let pty = spawn_shell(&terminal, &output_pending, proxy)?;

        // Lets the system deliver composed text (dead keys, CJK) as `Ime::Commit`.
        window.set_ime_allowed(true);

        Ok(Self {
            window,
            renderer,
            terminal,
            output_pending,
            pty,
            modifiers: ModifiersState::empty(),
        })
    }

    /// Draws what changed in the terminal.
    fn redraw(&mut self) {
        // The terminal is locked only while the instances are built, not while the
        // frame is presented, so the reader thread never waits for the display.
        self.renderer.update(&mut lock(&self.terminal));
        self.window.pre_present_notify();
        if !self.renderer.present() {
            self.window.request_redraw();
        }
    }

    /// The display's scale factor changed: rebuild the font and refit the window.
    fn scale_factor_changed(&mut self, scale_factor: f64) {
        self.renderer.set_scale_factor(scale_factor);
        let (width, height) = grid_pixel_size(
            self.renderer.cell_metrics(),
            ROWS,
            COLS,
            self.renderer.padding(),
        );
        let _ = self
            .window
            .request_inner_size(PhysicalSize::new(width, height));
        self.sync_size();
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
/// The window size that fits the grid and its padding exactly.
fn grid_size(font: &Font, scale_factor: f64) -> PhysicalSize<u32> {
    let padding = scaled_padding(PADDING_PT, scale_factor);
    let (width, height) = grid_pixel_size(font.cell_metrics(), ROWS, COLS, padding);
    PhysicalSize::new(width, height)
}

/// Starts the user's shell and feeds its output into `terminal`.
fn spawn_shell(
    terminal: &SharedTerminal,
    output_pending: &Arc<AtomicBool>,
    proxy: EventLoopProxy<UserEvent>,
) -> anyhow::Result<Pty> {
    let mut options = SpawnOptions::default_shell();
    options.size = Size {
        rows: ROWS as u16,
        cols: COLS as u16,
    };

    let terminal = Arc::clone(terminal);
    let pending = Arc::clone(output_pending);
    let data_proxy = proxy.clone();
    let mut processor = Processor::new();
    let pty = Pty::spawn(
        &options,
        move |bytes| {
            processor.advance(&mut lock(&terminal), bytes);
            if !pending.swap(true, Ordering::AcqRel) {
                // The event loop may already be gone when the window was closed first.
                let _ = data_proxy.send_event(UserEvent::Output);
            }
        },
        move || {
            let _ = proxy.send_event(UserEvent::ShellExited);
        },
    )?;
    tracing::info!(shell = ?options.program, pid = pty.pid(), "shell started");
    Ok(pty)
}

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
            UserEvent::Output => {
                if let Some(gui) = &self.gui {
                    gui.output_pending.store(false, Ordering::Release);
                    gui.window.request_redraw();
                }
            }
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
                gui.scale_factor_changed(scale_factor);
            }
            WindowEvent::Occluded(false) => gui.window.request_redraw(),
            WindowEvent::ModifiersChanged(modifiers) => gui.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                gui.handle_key(&event);
            }
            WindowEvent::Ime(Ime::Commit(text)) => gui.write_to_shell(text.as_bytes()),
            WindowEvent::RedrawRequested => gui.redraw(),
            _ => {}
        }
    }
}
