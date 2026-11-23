use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use utrr_font::Font;
use utrr_input::{Key, KeypadKey, Modifiers, MouseButton, OptionAsMeta};
use utrr_pty::{Pty, Size, SpawnOptions};
use utrr_render::{
    BlinkStyle, GridSettings, Renderer, grid_dimensions, grid_pixel_size, min_window_size,
    scaled_padding,
};
use utrr_term::{Processor, Terminal};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    keyboard::{Key as WinitKey, KeyLocation, ModifiersKeyState, ModifiersState, NamedKey},
    platform::macos::{OptionAsAlt, WindowAttributesExtMacOS},
    window::{Window, WindowId},
};

use crate::blink::{BLINK_INTERVAL, BLINK_TIMEOUT, Blink, EXPAND_TRANSITION};
use crate::pointer::{self, Pointer};
use crate::settings::Settings;

/// Grid size of the window when it opens. Afterwards the grid follows the window size.
const INITIAL_ROWS: usize = 24;
const INITIAL_COLS: usize = 80;
/// The window cannot be made smaller than this many rows and columns.
const MIN_ROWS: usize = 10;
const MIN_COLS: usize = 40;

/// Window size in logical pixels before the font is known; it is fitted to the initial
/// grid right away.
const PROVISIONAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);

/// Events sent to the event loop from other threads.
#[derive(Debug)]
pub enum UserEvent {
    /// The shell wrote output and the screen needs redrawing.
    Output,
    /// The shell process ended; the window closes with it.
    ShellExited(Option<ExitStatus>),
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
    /// The `(rows, cols)` the terminal, the renderer and the PTY currently have.
    grid: (usize, usize),
    modifiers: ModifiersState,
    /// Which `option` keys are held, to tell the left one from the right one.
    left_option: bool,
    right_option: bool,
    /// The window has the keyboard focus.
    focused: bool,
    blink: Blink,
    /// The cursor level last given to the renderer.
    cursor_level: f32,
    /// The mouse pointer's position in physical pixels, and what it has done.
    position: (f64, f64),
    pointer: Pointer,
}

impl Gui {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<UserEvent>,
        settings: &Settings,
    ) -> anyhow::Result<Self> {
        let attributes = Window::default_attributes()
            .with_title("uTrr")
            .with_option_as_alt(winit_option_as_alt(OPTION_AS_META))
            .with_inner_size(PROVISIONAL_SIZE);
        let window = Arc::new(event_loop.create_window(attributes)?);
        let scale_factor = window.scale_factor();

        // Size the window to fit the grid exactly, now that the cell size is known.
        let font = Font::load(settings.font_size_pt, scale_factor)?;
        let size = initial_window_size(&font, scale_factor, settings.padding_pt);
        let size = window.request_inner_size(size).unwrap_or(size);
        let (rows, cols) = grid_dimensions(
            (size.width, size.height),
            font.cell_metrics(),
            scaled_padding(settings.padding_pt, scale_factor),
        );
        tracing::info!(
            width = size.width,
            height = size.height,
            rows,
            cols,
            scale_factor,
            "window created"
        );

        let mut renderer = Renderer::new(
            Arc::clone(&window),
            size.width,
            size.height,
            font,
            GridSettings {
                rows,
                cols,
                font_size_pt: settings.font_size_pt,
                scale_factor,
                padding_pt: settings.padding_pt,
                background: settings.background,
                foreground: settings.foreground,
                cursor: settings.cursor,
                palette: settings.palette.clone(),
            },
        )?;

        renderer.set_blink_style(CURSOR_BLINK_STYLE);

        let mut terminal = Terminal::new(rows, cols);
        terminal.set_default_cursor_style(settings.cursor_style);
        // What the terminal needs to answer the queries of the programs.
        terminal.set_default_colors(
            [
                settings.foreground.r,
                settings.foreground.g,
                settings.foreground.b,
            ],
            [
                settings.background.r,
                settings.background.g,
                settings.background.b,
            ],
        );
        let cell = renderer.cell_metrics();
        terminal.set_cell_pixels(cell.width, cell.height);
        let terminal: SharedTerminal = Arc::new(Mutex::new(terminal));
        let output_pending = Arc::new(AtomicBool::new(false));
        let pty = spawn_shell(&terminal, &output_pending, proxy, (rows, cols))?;

        // Lets the system deliver composed text (dead keys, CJK) as `Ime::Commit`.
        window.set_ime_allowed(true);

        let gui = Self {
            window,
            renderer,
            terminal,
            output_pending,
            pty,
            grid: (rows, cols),
            modifiers: ModifiersState::empty(),
            left_option: false,
            right_option: false,
            focused: true,
            blink: Blink::new(
                BLINK_INTERVAL,
                BLINK_TIMEOUT,
                blink_transition(CURSOR_BLINK_STYLE),
                Instant::now(),
            ),
            cursor_level: 1.0,
            position: (0.0, 0.0),
            pointer: Pointer::default(),
        };
        gui.update_min_window_size();
        Ok(gui)
    }

    /// Keeps the window from shrinking below [`MIN_ROWS`] × [`MIN_COLS`] cells.
    fn update_min_window_size(&self) {
        let (width, height) = min_window_size(
            self.renderer.cell_metrics(),
            MIN_ROWS,
            MIN_COLS,
            self.renderer.padding(),
        );
        self.window
            .set_min_inner_size(Some(PhysicalSize::new(width, height)));
    }

    /// Draws what changed in the terminal.
    fn redraw(&mut self) {
        // The terminal is locked only while the instances are built, not while the
        // frame is presented, so the reader thread never waits for the display.
        {
            let mut terminal = lock(&self.terminal);
            // A program can change the columns (DECCOLM) without the window changing;
            // the renderer and the shell follow before the frame is built.
            let size = (terminal.rows(), terminal.cols());
            if size != self.grid {
                self.renderer.resize_grid(size.0, size.1);
                if let Err(error) = self.pty.resize(pty_size(size.0, size.1)) {
                    tracing::warn!(%error, "failed to resize the shell's terminal");
                }
                self.grid = size;
                tracing::info!(
                    rows = size.0,
                    cols = size.1,
                    "terminal size changed by the program"
                );
            }
            self.renderer.update(&mut terminal);
        }
        self.window.pre_present_notify();
        if !self.renderer.present() {
            self.window.request_redraw();
        }
    }

    /// The display's scale factor changed: rebuild the font and recompute the grid.
    ///
    /// The window keeps its size; the grid gets more or fewer cells instead.
    fn scale_factor_changed(&mut self, scale_factor: f64) {
        self.renderer.set_scale_factor(scale_factor);
        let cell = self.renderer.cell_metrics();
        lock(&self.terminal).set_cell_pixels(cell.width, cell.height);
        self.update_min_window_size();
        self.sync_size();
    }

    /// Reconfigures the surface and the grid from the window's current physical size.
    fn sync_size(&mut self) {
        let size = self.window.inner_size();
        self.renderer.resize(size.width, size.height);
        self.update_grid(size);
        self.window.request_redraw();
    }

    /// Resizes the terminal, the renderer and the PTY when the window now holds a
    /// different number of rows or columns.
    ///
    /// The terminal goes first so that any output still written for the old size is
    /// interpreted with the new one; the shell only learns the new size at the end.
    fn update_grid(&mut self, size: PhysicalSize<u32>) {
        // A minimized window reports a zero size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        let (rows, cols) = grid_dimensions(
            (size.width, size.height),
            self.renderer.cell_metrics(),
            self.renderer.padding(),
        );
        if (rows, cols) == self.grid {
            return;
        }
        lock(&self.terminal).resize(rows, cols);
        self.renderer.resize_grid(rows, cols);
        if let Err(error) = self.pty.resize(pty_size(rows, cols)) {
            tracing::warn!(%error, "failed to resize the shell's terminal");
        }
        self.grid = (rows, cols);
        tracing::info!(rows, cols, "terminal resized");
    }

    /// Whether the cursor needs a timer: it is visible, blinks, and the window has focus.
    fn blink_active(&self) -> bool {
        if !self.focused {
            return false;
        }
        let terminal = lock(&self.terminal);
        terminal.cursor_visible() && terminal.cursor_style().blinking
    }

    /// Gives the renderer the cursor level, and asks for a frame when it changed.
    fn set_cursor_level(&mut self, level: f32) {
        if level != self.cursor_level {
            self.cursor_level = level;
            self.renderer.set_cursor_level(level);
            self.window.request_redraw();
        }
    }

    /// Shows the cursor at full size and restarts the blink interval, so it does not
    /// blink while the user types or the program writes.
    fn restart_blink(&mut self) {
        self.blink.reset(Instant::now());
        self.set_cursor_level(1.0);
    }

    /// Flips the blink phase when its interval has elapsed, shows the cursor at the level
    /// of the transition, and returns the deadline the event loop must wake up for, or
    /// `None` when nothing blinks.
    ///
    /// With a timeout configured, once the cursor has gone without activity for that
    /// long it is left on and the loop goes back to sleep: no more frames, so the GPU
    /// can release its memory.
    fn advance_blink(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let active = self.blink_active();
        if active && !self.blink.expired(now) {
            self.blink.tick(now);
        } else {
            self.blink.settle();
        }
        let level = self.blink.level(now);
        self.set_cursor_level(level);
        self.blink.deadline(active, now)
    }

    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        let modes = lock(&self.terminal).input_modes();
        if let Some(report) = pointer::focus_bytes(focused, modes) {
            self.write_to_shell(report);
        }
        self.renderer.set_focused(focused);
        self.restart_blink();
        self.window.request_redraw();
    }

    /// Writes to the shell the replies to the queries the program made (device
    /// attributes, cursor position, colors). It happens on this thread and not on the one
    /// that reads the shell, which must never wait on a program that does not read.
    fn flush_replies(&self) {
        let replies = lock(&self.terminal).take_replies();
        if !replies.is_empty() {
            self.write_to_shell(&replies);
        }
    }

    fn write_to_shell(&self, bytes: &[u8]) {
        if let Err(error) = self.pty.write_all(bytes) {
            tracing::warn!(%error, "failed to write to the shell");
        }
    }

    fn key_modifiers(&self) -> Modifiers {
        Modifiers {
            shift: self.modifiers.shift_key(),
            alt: self.modifiers.alt_key(),
            ctrl: self.modifiers.control_key(),
            logo: self.modifiers.super_key(),
            meta: OPTION_AS_META.acts_as_meta(self.left_option, self.right_option),
        }
    }

    fn handle_key(&self, event: &KeyEvent) {
        let mods = self.key_modifiers();
        let Some(key) = translate_key(event, mods) else {
            return;
        };
        let modes = pointer::key_modes(lock(&self.terminal).input_modes());
        if let Some(bytes) = utrr_input::encode(key, mods, modes) {
            self.write_to_shell(&bytes);
        }
    }

    /// The cell under the pointer, if it is over the text.
    fn cell_under_pointer(&self) -> Option<(usize, usize)> {
        let cell = self.renderer.cell_metrics();
        pointer::cell_at(
            self.position,
            (cell.width, cell.height),
            self.renderer.padding(),
            self.grid,
        )
    }

    /// Reports a mouse event to the program, if it listens to the mouse.
    fn send_mouse(&self, event: utrr_input::MouseEvent) {
        let modes = lock(&self.terminal).input_modes();
        let mods = self.key_modifiers();
        if let Some(bytes) = pointer::mouse_bytes(event, mods, modes) {
            self.write_to_shell(&bytes);
        }
    }

    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.position = (position.x, position.y);
        if let Some(cell) = self.cell_under_pointer()
            && let Some(event) = self.pointer.moved(cell)
        {
            self.send_mouse(event);
        }
    }

    fn mouse_input(&mut self, state: ElementState, button: winit::event::MouseButton) {
        let button = match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            winit::event::MouseButton::Right => MouseButton::Right,
            _ => return,
        };
        let event = match state {
            ElementState::Pressed => self.pointer.pressed(button, self.cell_under_pointer()),
            ElementState::Released => self.pointer.released(button),
        };
        if let Some(event) = event {
            self.send_mouse(event);
        }
    }

    fn mouse_wheel(&mut self, delta: MouseScrollDelta) {
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(position) => {
                let height = self.renderer.cell_metrics().height.max(1);
                (position.y / f64::from(height)) as f32
            }
        };
        let lines = self.pointer.wheel(lines);
        if lines == 0 {
            return;
        }
        let cell = self
            .cell_under_pointer()
            .or(self.pointer.cell())
            .unwrap_or((0, 0));
        let (modes, alternate) = {
            let terminal = lock(&self.terminal);
            (terminal.input_modes(), terminal.alternate_screen())
        };
        let bytes = pointer::wheel_bytes(lines, cell, self.key_modifiers(), modes, alternate);
        if !bytes.is_empty() {
            self.write_to_shell(&bytes);
        }
    }
}

/// Which `option` keys act as Meta. The default does nothing special: `option` composes
/// the characters of the keyboard. The configuration file will set it
/// (`macos-option-as-alt`).
const OPTION_AS_META: OptionAsMeta = OptionAsMeta::None;

/// How the cursor blinks: on and off, or shrinking and growing from its center. The
/// configuration file will set it (`cursor-blink-style`).
const CURSOR_BLINK_STYLE: BlinkStyle = BlinkStyle::Blink;

/// How long a change of the blink phase takes to show with `style`.
fn blink_transition(style: BlinkStyle) -> Duration {
    match style {
        BlinkStyle::Blink => Duration::ZERO,
        BlinkStyle::Expand => EXPAND_TRANSITION,
    }
}

/// Tells winit which `option` keys must not compose characters.
fn winit_option_as_alt(setting: OptionAsMeta) -> OptionAsAlt {
    match setting {
        OptionAsMeta::None => OptionAsAlt::None,
        OptionAsMeta::Left => OptionAsAlt::OnlyLeft,
        OptionAsMeta::Right => OptionAsAlt::OnlyRight,
        OptionAsMeta::Both => OptionAsAlt::Both,
    }
}

/// The window size that fits the initial grid and its padding exactly.
fn initial_window_size(
    font: &Font,
    scale_factor: f64,
    padding_pt: (f32, f32),
) -> PhysicalSize<u32> {
    let padding = scaled_padding(padding_pt, scale_factor);
    let (width, height) = grid_pixel_size(font.cell_metrics(), INITIAL_ROWS, INITIAL_COLS, padding);
    PhysicalSize::new(width, height)
}

fn pty_size(rows: usize, cols: usize) -> Size {
    let clamp = |value: usize| u16::try_from(value).unwrap_or(u16::MAX);
    Size {
        rows: clamp(rows),
        cols: clamp(cols),
    }
}

/// Records how the shell ended: quietly for a clean exit, as a warning otherwise.
fn log_shell_exit(status: Option<ExitStatus>) {
    match status {
        Some(status) if status.success() => tracing::info!("shell exited"),
        Some(status) => tracing::warn!(%status, "shell exited with a failure"),
        None => tracing::warn!("shell exited with an unknown status"),
    }
}

/// Starts the user's shell and feeds its output into `terminal`.
fn spawn_shell(
    terminal: &SharedTerminal,
    output_pending: &Arc<AtomicBool>,
    proxy: EventLoopProxy<UserEvent>,
    (rows, cols): (usize, usize),
) -> anyhow::Result<Pty> {
    let mut options = SpawnOptions::default_shell();
    options.size = pty_size(rows, cols);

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
        move |status| {
            let _ = proxy.send_event(UserEvent::ShellExited(status));
        },
    )?;
    tracing::info!(shell = ?options.program, pid = pty.pid(), "shell started");
    Ok(pty)
}

/// `F1` to `F12` as a number.
fn function_key_number(key: NamedKey) -> Option<u8> {
    Some(match key {
        NamedKey::F1 => 1,
        NamedKey::F2 => 2,
        NamedKey::F3 => 3,
        NamedKey::F4 => 4,
        NamedKey::F5 => 5,
        NamedKey::F6 => 6,
        NamedKey::F7 => 7,
        NamedKey::F8 => 8,
        NamedKey::F9 => 9,
        NamedKey::F10 => 10,
        NamedKey::F11 => 11,
        NamedKey::F12 => 12,
        _ => return None,
    })
}

/// The numeric keypad key that types `text`.
fn keypad_key(text: &str) -> Option<KeypadKey> {
    Some(match text {
        "*" => KeypadKey::Multiply,
        "+" => KeypadKey::Add,
        "," => KeypadKey::Comma,
        "-" => KeypadKey::Subtract,
        "." => KeypadKey::Decimal,
        "/" => KeypadKey::Divide,
        digit => {
            let mut chars = digit.chars();
            let value = chars.next()?.to_digit(10)?;
            if chars.next().is_some() {
                return None;
            }
            KeypadKey::Digit(value as u8)
        }
    })
}

/// Converts a winit key event into the windowing-independent key type.
fn translate_key(event: &KeyEvent, mods: Modifiers) -> Option<Key<'_>> {
    Some(match &event.logical_key {
        WinitKey::Named(NamedKey::Enter) if event.location == KeyLocation::Numpad => {
            Key::Keypad(KeypadKey::Enter)
        }
        WinitKey::Character(text) if event.location == KeyLocation::Numpad => {
            Key::Keypad(keypad_key(text.as_str())?)
        }
        WinitKey::Named(NamedKey::Enter) => Key::Enter,
        WinitKey::Named(NamedKey::Backspace) => Key::Backspace,
        WinitKey::Named(NamedKey::Tab) => Key::Tab,
        WinitKey::Named(NamedKey::Escape) => Key::Escape,
        WinitKey::Named(NamedKey::ArrowUp) => Key::ArrowUp,
        WinitKey::Named(NamedKey::ArrowDown) => Key::ArrowDown,
        WinitKey::Named(NamedKey::ArrowLeft) => Key::ArrowLeft,
        WinitKey::Named(NamedKey::ArrowRight) => Key::ArrowRight,
        WinitKey::Named(NamedKey::Home) => Key::Home,
        WinitKey::Named(NamedKey::End) => Key::End,
        WinitKey::Named(NamedKey::Insert) => Key::Insert,
        WinitKey::Named(NamedKey::Delete) => Key::Delete,
        WinitKey::Named(NamedKey::PageUp) => Key::PageUp,
        WinitKey::Named(NamedKey::PageDown) => Key::PageDown,
        WinitKey::Named(named) if function_key_number(*named).is_some() => {
            Key::Function(function_key_number(*named)?)
        }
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
    settings: Settings,
    gui: Option<Gui>,
    error: Option<anyhow::Error>,
}

impl App {
    pub fn new(proxy: EventLoopProxy<UserEvent>, settings: Settings) -> Self {
        Self {
            proxy,
            settings,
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
        match Gui::new(event_loop, self.proxy.clone(), &self.settings) {
            Ok(gui) => self.gui = Some(gui),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::ShellExited(status) => {
                log_shell_exit(status);
                // Dropping the `Gui` on the way out cleans up what the shell left behind.
                event_loop.exit();
            }
            UserEvent::Output => {
                if let Some(gui) = self.gui.as_mut() {
                    // The flag goes down before the replies are taken, so a reply left by
                    // the reader right after raises a new event instead of being lost.
                    gui.output_pending.store(false, Ordering::Release);
                    gui.flush_replies();
                    gui.restart_blink();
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
            WindowEvent::ModifiersChanged(modifiers) => {
                gui.modifiers = modifiers.state();
                gui.left_option = modifiers.lalt_state() == ModifiersKeyState::Pressed;
                gui.right_option = modifiers.ralt_state() == ModifiersKeyState::Pressed;
            }
            WindowEvent::Focused(focused) => gui.set_focused(focused),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                gui.restart_blink();
                gui.handle_key(&event);
            }
            WindowEvent::CursorMoved { position, .. } => gui.cursor_moved(position),
            WindowEvent::MouseInput { state, button, .. } => gui.mouse_input(state, button),
            WindowEvent::MouseWheel { delta, .. } => gui.mouse_wheel(delta),
            WindowEvent::Ime(Ime::Commit(text)) => gui.write_to_shell(text.as_bytes()),
            WindowEvent::RedrawRequested => gui.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gui) = self.gui.as_mut() else {
            return;
        };
        // Wake up only for the next blink; with nothing to animate, sleep until an event.
        event_loop.set_control_flow(match gui.advance_blink() {
            Some(deadline) => ControlFlow::WaitUntil(deadline),
            None => ControlFlow::Wait,
        });
    }
}

#[cfg(test)]
mod option_tests {
    use super::*;

    #[test]
    fn option_composes_characters_by_default() {
        assert_eq!(OPTION_AS_META, OptionAsMeta::None);
        assert_eq!(winit_option_as_alt(OPTION_AS_META), OptionAsAlt::None);
    }

    #[test]
    fn each_setting_maps_to_the_matching_winit_one() {
        assert_eq!(
            winit_option_as_alt(OptionAsMeta::Left),
            OptionAsAlt::OnlyLeft
        );
        assert_eq!(
            winit_option_as_alt(OptionAsMeta::Right),
            OptionAsAlt::OnlyRight
        );
        assert_eq!(winit_option_as_alt(OptionAsMeta::Both), OptionAsAlt::Both);
    }

    #[test]
    fn the_cursor_blinks_on_and_off_by_default() {
        assert_eq!(CURSOR_BLINK_STYLE, BlinkStyle::Blink);
        assert_eq!(blink_transition(BlinkStyle::Blink), Duration::ZERO);
    }

    #[test]
    fn the_expand_style_has_a_transition() {
        assert_eq!(blink_transition(BlinkStyle::Expand), EXPAND_TRANSITION);
    }
}
