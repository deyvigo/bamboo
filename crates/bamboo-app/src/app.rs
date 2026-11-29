use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use bamboo_font::Font;
use bamboo_input::{
    Action, BindMods, ExtendAction, Key, KeypadKey, Modifiers, MouseButton, OptionAsMeta, Outcome,
    PaneSide, Sequencer, Trigger,
};
use bamboo_render::{
    BAR_TEXT_SCALE, Preedit, Rgb, SIDEBAR_ICON_COLORS, SearchBox, SidebarEntry, TabEdit, TabHover,
};
use bamboo_render::{
    BlinkStyle, GridSettings, PaneFrame, PaneLayout, Renderer, grid_dimensions, grid_pixel_size,
    min_window_size, scaled_padding, tab_bar_height,
};
use bamboo_term::{Link, SelectionMove, Terminal};
use bamboo_ui::{
    Direction, Divider, Dock, EditKey, EditOutcome, Hit, LineEdit, SIDEBAR_EDGE_GRAB_PT,
    SIDEBAR_WIDTH_PT, Side, SidebarHit, SidebarWidth, StripBar, StripOptions, TabStrip, Tabs,
    on_sidebar_edge,
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    keyboard::{
        Key as WinitKey, KeyLocation, ModifiersKeyState, ModifiersState, NamedKey, PhysicalKey,
    },
    monitor::MonitorHandle,
    platform::macos::{OptionAsAlt, WindowAttributesExtMacOS},
    window::{CursorIcon, Fullscreen, Window, WindowId},
};

use crate::activity;
use crate::appearance;
use crate::bar_scroll::{BAR_SCROLL_FRAME, BarScroll};
use crate::blink::{BLINK_INTERVAL, BLINK_TIMEOUT, Blink, EXPAND_TRANSITION};
use crate::clipboard::{self, SystemClipboard};
use crate::closing;
use crate::composing::{compose, preedit};
use crate::cursor_layer::CursorLayerHost;
use crate::dialog;
use crate::directory::{self, Inherited, Places, is_dir};
use crate::latency::{self, Probe};
use crate::links;
use crate::menu::{self, MenuChoice};
use crate::notices::Notices;
use crate::pacing::{self, FramePacer};
use crate::paste;
use crate::peek::Peek;
use crate::placement::{self, Screen};
use crate::pointer::{self, MULTI_CLICK, Pointer, Selector};
use crate::renaming::{RenameInput, RenameTarget, Renaming, rename_input};
use crate::searching::{SearchField, SearchInput, search_input};
use crate::session::{Session, SessionId, SharedTerminal, color_bytes, pty_size};
use crate::session_state::{self, SavedSession, SavedTab, SavedWindow};
use crate::settings::{
    Changes, Settings, missing_before_main, size_after_reload, stepped_font_size,
    window_title_with_fonts,
};
use crate::state::{self, SavedState};
use crate::sync::SyncGate;
use crate::tab::Tab;
use crate::watcher::{self, ConfigWatcher, Debounce};

/// Grid size of the window when it opens. Afterwards the grid follows the window size.
const INITIAL_ROWS: usize = 24;
const INITIAL_COLS: usize = 80;
/// The window cannot be made smaller than this many rows and columns.
const MIN_ROWS: usize = 10;
const MIN_COLS: usize = 40;

/// The fewest cells of text an entry of the sidebar shows its name in; a narrower
/// sidebar unfolds to edit one.
const MIN_LABEL_CELLS: usize = 3;

/// The height of the tab bar, in points, until `tab-bar-height` exists (H8.8). It is the
/// default of that setting.
const TAB_BAR_PT: f32 = 36.0;
/// How much bigger the text of the tab bar and the sidebar is than [`BAR_TEXT_SCALE`] of
/// `font-size`, in points.
const BAR_TEXT_EXTRA_PT: f32 = 1.0;
/// The room the buttons of a macOS window take at the left of its top row, in points:
/// a sidebar narrower than this leaves them out of the tab bar.
const TITLE_BUTTONS_PT: f32 = 78.0;

/// Window size in logical pixels before the font is known; it is fitted to the initial
/// grid right away.
const PROVISIONAL_SIZE: LogicalSize<f64> = LogicalSize::new(960.0, 600.0);

/// A screen in points, in the coordinates of the desktop.
fn screen(monitor: MonitorHandle) -> Screen {
    let scale = monitor.scale_factor();
    let at = monitor.position().to_logical::<f32>(scale);
    let size = monitor.size().to_logical::<f32>(scale);
    Screen {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    }
}

/// How long the panes glide to their places after a split or a close (H13.1).
const PANE_GLIDE: Duration = Duration::from_millis(180);

/// The panes of the active tab gliding from where they were: each terminal already has
/// its final size, and its border and the part of it drawn move (H13.1).
struct PaneGlide {
    start: Instant,
    /// Where each pane was.
    from: Vec<(SessionId, bamboo_ui::Rect)>,
    /// The new pane of a split, which grows from the line of the split.
    grows: Option<(SessionId, Direction)>,
    /// Where the closed pane was: its border shrinks to its center.
    gone: Option<bamboo_ui::Rect>,
}

impl PaneGlide {
    /// How far it is at `now`, from 0 to 1, slowing down at the end.
    fn progress(&self, now: Instant) -> f32 {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / PANE_GLIDE.as_secs_f32();
        1.0 - (1.0 - t.min(1.0)).powi(3)
    }

    /// Where the pane `id`, going to `to`, is drawn at `progress`.
    fn place(&self, id: SessionId, to: bamboo_ui::Rect, progress: f32) -> bamboo_ui::Rect {
        let from = self
            .from
            .iter()
            .find(|(pane, _)| *pane == id)
            .map(|(_, rect)| *rect)
            .or_else(|| {
                self.grows
                    .filter(|(pane, _)| *pane == id)
                    .map(|(_, direction)| to.collapsed(direction))
            })
            .unwrap_or(to);
        from.lerp(to, progress)
    }
}

/// Lines between panes being dragged (H13.2): the one under the pointer with the left
/// button, or the nearest edges of the pane under it with the right one and the modifier
/// of [`resize_modifier`].
struct PaneDrag {
    /// Each line, with where it was when the drag started.
    lines: Vec<(Divider, f32)>,
    /// Where the pointer was then.
    start: (f64, f64),
    /// The button that holds them.
    button: MouseButton,
}

/// The smallest a pane gets: a split that would leave less is not made (H13.1 R4).
const MIN_PANE_ROWS: usize = 3;
const MIN_PANE_COLS: usize = 10;

/// How long the configuration file must stay unchanged before it is read again: one
/// save makes several events.
const CONFIG_QUIET: Duration = Duration::from_millis(50);
/// How long after the first output of a burst the title of its tab is made again: by
/// then the program a command started is usually in the foreground.
const TITLE_DELAY: Duration = Duration::from_millis(100);

/// Events sent to the event loop from other threads.
#[derive(Debug)]
pub enum UserEvent {
    /// The shell of a session wrote output, and the screen needs redrawing if it is the
    /// one shown.
    Output(SessionId),
    /// The shell of a session ended: its tab closes, and the window with the last one.
    ShellExited(SessionId, Option<ExitStatus>),
    /// The configuration file changed. The reload waits for [`CONFIG_QUIET`] to pass.
    ConfigChanged,
    /// `SIGUSR2`: read the configuration again right away.
    ReloadConfig,
    /// The Dock icon was clicked, or Bamboo opened again while it runs (H12.5): a new
    /// window without one, the one there is to the front otherwise.
    Reopen,
}

fn lock(terminal: &SharedTerminal) -> MutexGuard<'_, Terminal> {
    terminal.lock()
}

struct Gui {
    window: Arc<Window>,
    /// The title the window has now: it says whether the configuration has mistakes.
    title: String,
    /// What the title is made of: the mistakes of the configuration, the families
    /// `font-family` names that are not installed and the main file for the first.
    config_warnings: Vec<bamboo_config::Warning>,
    missing_fonts: Vec<String>,
    main_config: Option<PathBuf>,
    renderer: Renderer,
    /// The layer that blinks the cursor without frames, on macOS (H12.6).
    cursor_host: Option<CursorLayerHost>,
    /// What the cursor layer shows, while it shows the cursor instead of the grid.
    cursor_in_layer: Option<bamboo_render::CursorLayer>,
    /// The sessions of the active window of the sidebar, one per tab.
    tabs: Tabs<Tab>,
    /// The windows of the sidebar. The active one keeps its tabs in `tabs` while it is
    /// shown, and an empty list here.
    windows: Tabs<WindowSlot>,
    /// What of the sidebar is under the pointer.
    sidebar_hover: Option<SidebarHit>,
    /// How wide the sidebar is, in points, and where it is gliding to. Hidden by the
    /// configuration it keeps its width, for when it shows again (and for what is saved).
    sidebar: SidebarWidth,
    /// Whether the configuration hides the sidebar: the width it takes in the window.
    dock: Dock,
    /// The sidebar peeks while the name of a window is edited in it, even with the
    /// shortcut of `peek_sidebar` up.
    rename_peek: bool,
    /// What was saved when Bamboo last closed: kept for what this session cannot tell,
    /// like the size of a window that closes in full screen.
    saved: SavedState,
    /// The edge of the sidebar is being dragged.
    sidebar_drag: bool,
    /// The id the next window of the sidebar gets.
    next_window: u64,
    /// When and on which entry the left button last went down on the sidebar, for a
    /// double click.
    last_sidebar_click: Option<(Instant, usize)>,
    /// The entry being dragged along the sidebar while the left button is held.
    entry_drag: Option<usize>,
    /// The pointer is on the edge of the sidebar or on a line between panes: the cursor
    /// that resizes it shows.
    on_edge: Option<CursorIcon>,
    /// The shape of the pointer last set (H8.11 R6).
    pointer_icon: CursorIcon,
    /// The pointer is over the `+` that opens a tab, which shows its border.
    new_tab_hover: bool,
    /// When `toggle_fullscreen` asked for a change the system may still be animating.
    fullscreen_since: Option<Instant>,
    /// The lines between panes being dragged while a button is held (H13.2).
    pane_drag: Option<PaneDrag>,
    /// The terminal of the active tab, the one drawn and typed into.
    terminal: SharedTerminal,
    /// The id the next session gets.
    next_session: SessionId,
    /// The home directory, Bamboo's own and the name of the machine, for where a new
    /// shell starts.
    places: Places,
    proxy: EventLoopProxy<UserEvent>,
    /// What the configuration gave, to see what a reload changes. Its `font_size_pt` is
    /// the size in use, which the font keybindings can change.
    settings: Settings,
    /// The `font-size` of the configuration file, which `reset_font_size` goes back to.
    config_font_size: f32,
    /// The steps of the sequence of shortcuts that waits for its next step, if any.
    sequencer: Sequencer,
    /// What the notice at the bottom right shows: the pending sequence or `Copied`.
    notices: Notices,
    /// The notice the renderer has, to give it only a new one.
    shown_notice: Option<String>,
    /// Keeps the watch on the configuration file alive; `None` when it could not start.
    config_watcher: Option<ConfigWatcher>,
    /// Set while a `ConfigChanged` event is queued, so a burst wakes the loop once.
    config_pending: Arc<AtomicBool>,
    config_debounce: Debounce,
    /// The `(rows, cols)` the renderer has, and the terminal and the PTY of the active tab.
    grid: (usize, usize),
    modifiers: ModifiersState,
    /// Which `option` keys are held, to tell the left one from the right one.
    left_option: bool,
    right_option: bool,
    /// The window has the keyboard focus.
    focused: bool,
    /// The home directory, written `~` in `{cwd}`.
    home: Option<PathBuf>,
    blink: Blink,
    /// The cursor level last given to the renderer.
    cursor_level: f32,
    /// The mouse pointer's position in physical pixels, and what it has done.
    position: (f64, f64),
    pointer: Pointer,
    /// The state of the selection gesture of the left button.
    selector: Selector,
    /// A button went down on the tab bar: its release is the bar's too.
    bar_press: bool,
    /// When and on which tab the left button last went down on the bar, for a double
    /// click.
    last_bar_click: Option<(Instant, usize)>,
    /// The tab being dragged along the bar while the left button is held.
    bar_drag: Option<usize>,
    /// The name of a tab being edited in the bar.
    renaming: Option<Renaming>,
    /// The search being typed over the terminal of the active tab.
    search: Option<SearchField>,
    /// The text the input method is composing, shown where the text goes (H11.5).
    preedit: Option<Preedit>,
    /// The cell of the cursor the input method was last told, for its window of
    /// candidates.
    ime_cell: Option<(usize, usize)>,
    /// The input method is off while `cmd` is held, after a composition was cancelled
    /// for a shortcut: it comes back when `cmd` is released.
    ime_paused: bool,
    /// How long typed keys take to be seen, with `BAMBOO_LOG=bamboo_app::latency=debug`
    /// (H12.1).
    latency: Probe,
    /// When the last frame was handed to macOS, and whether a key just showed the
    /// cursor again (H12.1, to explain slow frames).
    last_present: Option<Instant>,
    /// At most one frame per refresh, unless urgent (H12.1 R9).
    pacer: FramePacer,
    /// When the view moves next while a selection is dragged above or below the text,
    /// with the pointer still or not (H6.2 R9).
    autoscroll_at: Option<Instant>,
    /// The window changed size: the next frame is drawn at once.
    size_changed: bool,
    key_showed_cursor: bool,
    /// The link under the pointer while `cmd` is held, underlined (H11.2).
    link: Option<Link>,
    /// The left button went down on a link: its release does nothing either.
    link_press: bool,
    /// How far the row of tabs is scrolled when they do not all fit in the bar.
    bar_scroll: BarScroll,
    /// How far the column of entries of the sidebar is scrolled when they do not all fit.
    sidebar_scroll: BarScroll,
    /// The active window and how many there were when the sidebar last showed the active
    /// one in its place: when they change, it scrolls to it again.
    sidebar_revealed: Option<(usize, usize)>,
    /// Whether the folded sidebar peeks over the terminal, held by the shortcut.
    peek: Peek<PhysicalKey>,
    /// Holds the content of the active terminal back during a synchronized update.
    sync: SyncGate,
    /// Whether the last frame kept the content of the terminal held back.
    terminal_held: bool,
    /// The width the sidebar peeks with, gliding open and closed; `None` when it does not
    /// peek nor is closing.
    peek_width: Option<SidebarWidth>,
    /// The physical key of the key going down and the modifiers of its shortcut, for
    /// `peek_sidebar` to know what holds it.
    pressed_key: Option<(PhysicalKey, BindMods)>,
    /// The tab under the pointer, which shows its `×`.
    bar_hover: Option<TabHover>,
    /// The pointer is over the window.
    pointer_inside: bool,
    /// Whether the system moves the window from the place of the title bar.
    movable: bool,
    /// The room left for the buttons of the window, in points, as last given to the
    /// renderer.
    title_buttons: f32,
    clipboard: SystemClipboard,
    /// Where each pane of the active tab was last placed (its outer edge, in physical
    /// pixels of the window), to glide from (H13.1).
    pane_rects: Vec<(SessionId, bamboo_ui::Rect)>,
    /// The panes gliding to their places after a split or a close.
    pane_glide: Option<PaneGlide>,
}

impl Gui {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<UserEvent>,
        settings: &Settings,
        config_warnings: Vec<bamboo_config::Warning>,
        config_files: &[PathBuf],
    ) -> anyhow::Result<Self> {
        let main_config = config_files.first().cloned();
        let title = window_title_with_fonts(&config_warnings, &[], main_config.as_deref());
        // The window opens as it was when Bamboo closed: with its size, and in its place
        // if that is still on a screen (H9.6, H9.9).
        let saved = state::load();
        let size_pt = saved.window.map_or(PROVISIONAL_SIZE, |(width, height)| {
            LogicalSize::new(f64::from(width), f64::from(height))
        });
        let place = saved.position.filter(|&position| {
            let screens: Vec<Screen> = event_loop.available_monitors().map(screen).collect();
            let shown = placement::visible(position, size_pt.width as f32, TAB_BAR_PT, &screens);
            if !shown {
                tracing::info!(
                    ?position,
                    "the saved place of the window is off the screens"
                );
            }
            shown
        });
        let mut attributes = Window::default_attributes()
            .with_title(&title)
            .with_option_as_alt(winit_option_as_alt(OPTION_AS_META))
            .with_transparent(settings.transparent())
            .with_titlebar_transparent(true)
            // The tab bar goes where the title was: the content takes the whole window,
            // and the buttons of the window sit over the top of the sidebar.
            .with_fullsize_content_view(true)
            .with_title_hidden(true)
            .with_inner_size(size_pt);
        if let Some((x, y)) = place {
            attributes = attributes.with_position(LogicalPosition::new(f64::from(x), f64::from(y)));
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let scale_factor = window.scale_factor();

        // Size the window to fit the grid exactly, now that the cell size is known.
        let (font, missing_fonts) = load_font(settings, scale_factor)?;
        let bar_font = load_bar_font(settings, settings.font_size_pt, scale_factor);
        let bar_cell = bar_font
            .as_ref()
            .map_or_else(|| font.cell_metrics(), |(font, _)| font.cell_metrics());
        let bar = tab_bar_height(TAB_BAR_PT, scale_factor, bar_cell);
        // The sidebar starts as it was when Bamboo closed; with nothing saved, folded:
        // as wide as the tab bar is tall.
        let sidebar_width = SidebarWidth::restored(
            (bar as f64 / scale_factor) as f32,
            SIDEBAR_WIDTH_PT,
            saved.sidebar_width.unwrap_or(SIDEBAR_WIDTH_PT),
            saved.sidebar_folded.unwrap_or(true),
        );
        let dock = Dock::new(!settings.sidebar_visible);
        let sidebar_pt = dock.value(sidebar_width.target(), Instant::now());
        let sidebar = (f64::from(sidebar_pt) * scale_factor).round() as u32;
        let size = match saved.window {
            Some((width, height)) => {
                LogicalSize::new(f64::from(width), f64::from(height)).to_physical(scale_factor)
            }
            None => initial_window_size(&font, scale_factor, settings.padding_pt, (sidebar, bar)),
        };
        let size = window.request_inner_size(size).unwrap_or(size);
        if let Some((x, y)) = place {
            // Showing a new window, macOS moves it to fit in the screen: a window left a
            // little over an edge goes back to that place, as a move does not fit it.
            window.set_outer_position(LogicalPosition::new(f64::from(x), f64::from(y)));
        }
        let (rows, cols) = grid_dimensions(
            (
                size.width.saturating_sub(sidebar),
                size.height.saturating_sub(bar),
            ),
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
                selection: settings.selection,
                palette: settings.palette.clone(),
                opacity: settings.opacity,
                tab_bar_pt: TAB_BAR_PT,
            },
        )?;
        appearance::set_background(&window, settings.background, settings.opacity);
        appearance::pin_frames_to_top_left(&window);
        let cursor_host = CursorLayerHost::new(&window, &mut renderer);
        if cursor_host.is_none() && cfg!(target_os = "macos") {
            tracing::warn!("no cursor layer: the cursor blinks with frames");
        }
        if settings.blur > 0 {
            appearance::set_blur(&window, settings.blur);
        }

        renderer.set_blink_style(settings.blink_style);
        renderer.set_tab_activity_color(settings.tab_activity);
        renderer.set_tab_bar_style(settings.tab_bar_style);
        renderer.set_sidebar(sidebar_pt);
        renderer.set_sidebar_toggle(settings.sidebar_visible);
        let title_buttons = title_buttons_pt(&window);
        renderer.set_title_buttons(title_buttons);
        if let Some((font, size_pt)) = bar_font {
            renderer.set_bar_font(font, size_pt);
        }
        renderer.set_tab_strip(StripOptions {
            min_width: settings.tab_min_width,
            scroll: 0.0,
        });
        renderer.set_break_at_cursor(settings.break_ligatures_at_cursor);

        let cell = renderer.cell_metrics();
        let places = Places::current();
        // With `window-save-state = always`, the windows and tabs of last time (H11.3):
        // the first shell is the one of the tab that was active.
        let restored = (settings.save_state == bamboo_config::SaveState::Always)
            .then(session_state::load)
            .flatten();
        let restored_dir = restored
            .as_ref()
            .and_then(|session| session.windows.get(session.active_window))
            .and_then(|window| window.tabs.get(window.active_tab))
            .and_then(|tab| tab.dir.clone())
            .filter(|dir| is_dir(dir));
        // The first tab has no tab to inherit from.
        let cwd = restored_dir.or_else(|| {
            directory::choose(&settings.working_directory, None, &places.env(), &is_dir)
        });
        let first = Session::spawn(
            0,
            settings,
            cwd,
            (cell.width, cell.height),
            (rows, cols),
            proxy.clone(),
        )?;
        let terminal = Arc::clone(&first.terminal);
        renderer.set_tab_bar(&[first.title.as_str()], 0);
        let config_pending = Arc::new(AtomicBool::new(false));
        let config_watcher = start_config_watch(&proxy, &config_pending, config_files);

        // Lets the system deliver composed text (dead keys, CJK) as `Ime::Commit`.
        window.set_ime_allowed(true);

        let mut gui = Self {
            window,
            title,
            config_warnings,
            missing_fonts,
            main_config,
            renderer,
            cursor_host,
            cursor_in_layer: None,
            tabs: Tabs::new(Tab::new(first)),
            windows: Tabs::new(WindowSlot::new(0, None)),
            sidebar_hover: None,
            sidebar: sidebar_width,
            dock,
            rename_peek: false,
            saved,
            sidebar_drag: false,
            next_window: 1,
            last_sidebar_click: None,
            entry_drag: None,
            on_edge: None,
            pointer_icon: CursorIcon::Default,
            new_tab_hover: false,
            fullscreen_since: None,
            pane_drag: None,
            terminal,
            next_session: 1,
            places,
            proxy,
            settings: settings.clone(),
            config_font_size: settings.font_size_pt,
            sequencer: Sequencer::new(),
            notices: Notices::default(),
            shown_notice: None,
            config_watcher,
            config_pending,
            config_debounce: Debounce::new(CONFIG_QUIET),
            grid: (rows, cols),
            modifiers: ModifiersState::empty(),
            left_option: false,
            right_option: false,
            focused: true,
            home: std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from),
            blink: Blink::new(
                BLINK_INTERVAL,
                BLINK_TIMEOUT,
                blink_transition(settings.blink_style),
                Instant::now(),
            ),
            cursor_level: 1.0,
            position: (0.0, 0.0),
            pointer: Pointer::default(),
            selector: Selector::default(),
            bar_press: false,
            last_bar_click: None,
            bar_drag: None,
            renaming: None,
            search: None,
            preedit: None,
            ime_cell: None,
            ime_paused: false,
            latency: Probe::default(),
            last_present: None,
            pacer: FramePacer::default(),
            autoscroll_at: None,
            size_changed: false,
            key_showed_cursor: false,
            link: None,
            link_press: false,
            bar_scroll: BarScroll::default(),
            sidebar_scroll: BarScroll::default(),
            sidebar_revealed: None,
            peek: Peek::default(),
            sync: SyncGate::default(),
            terminal_held: false,
            peek_width: None,
            pressed_key: None,
            bar_hover: None,
            pointer_inside: false,
            movable: true,
            title_buttons,
            clipboard: SystemClipboard::new(),
            pane_rects: Vec::new(),
            pane_glide: None,
        };
        gui.update_min_window_size();
        gui.update_refresh();
        if let Some(session) = restored {
            gui.restore_session(session);
        }
        // The first pane takes its place inside its border (H13.1).
        gui.layout_panes();
        gui.refresh_sidebar();
        gui.set_movable(false);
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
        let width = width + self.renderer.sidebar_width();
        let height = height + self.renderer.tab_bar_height();
        self.window
            .set_min_inner_size(Some(PhysicalSize::new(width, height)));
    }

    /// Runs `apply` on the terminal of every tab: what the configuration says about them
    /// reaches the tabs in the background too.
    fn each_terminal(&self, mut apply: impl FnMut(&mut Terminal)) {
        let others = self.windows.iter().flat_map(|slot| slot.tabs.iter());
        for session in self.tabs.iter().chain(others).flat_map(Tab::sessions) {
            apply(&mut lock(&session.terminal));
        }
    }

    /// Gives every terminal the size of a cell in pixels, for the programs that ask.
    fn share_cell_pixels(&self) {
        let cell = self.renderer.cell_metrics();
        self.each_terminal(|terminal| terminal.set_cell_pixels(cell.width, cell.height));
    }

    /// Reads the configuration again and applies what changed. A file that is missing or
    /// unreadable (a save that replaces it is in progress, or it was deleted) leaves the
    /// configuration as it is.
    fn reload_config(&mut self) {
        let started = Instant::now();
        let loaded = bamboo_config::read_config();
        for warning in &loaded.warnings {
            tracing::warn!("configuration: {warning}");
        }
        let Some(config) = loaded.config else {
            tracing::warn!("configuration: no file could be read, keeping the current one");
            return;
        };
        self.show_config_errors(&loaded.warnings, loaded.path.as_deref());
        self.follow_config_files(&loaded.files);
        let mut new = Settings::from_config(&config);
        let file_size = new.font_size_pt;
        new.font_size_pt =
            size_after_reload(self.config_font_size, file_size, self.settings.font_size_pt);
        let bar_size_changed = file_size != self.config_font_size;
        self.config_font_size = file_size;
        crate::logging::set_level(&new.log_level);
        let changes = self.apply_settings(new);
        if bar_size_changed
            || changes.bar_font_family
            || changes.font_family
            || changes.font_weight
            || changes.font_features
        {
            self.reload_bar_font();
        }
        if changes.is_empty() {
            tracing::info!("configuration reloaded: nothing changed");
        } else {
            tracing::info!(
                ?changes,
                elapsed_us = started.elapsed().as_micros() as u64,
                "configuration reloaded"
            );
        }
    }

    /// Loads the font of the bars again from the configuration, after its family, weights,
    /// features or `font-size` changed. `cmd +` and `cmd -` do not touch it.
    fn reload_bar_font(&mut self) {
        if let Some((font, size_pt)) = load_bar_font(
            &self.settings,
            self.config_font_size,
            self.window.scale_factor(),
        ) {
            self.renderer.set_bar_font(font, size_pt);
            self.update_min_window_size();
            self.sync_size();
        }
    }

    /// Watches the files the configuration just read, besides the places the main one
    /// may be: an `include` that was added is now watched and one that was removed is not.
    fn follow_config_files(&mut self, files: &[PathBuf]) {
        if let Some(watcher) = self.config_watcher.as_mut() {
            watcher.retarget(&watched_paths(files));
        }
    }

    /// Puts the mistakes of the configuration in the title of the window, or takes them
    /// out when there are none. The window is only touched when the title changes.
    fn show_config_errors(&mut self, warnings: &[bamboo_config::Warning], main: Option<&Path>) {
        self.config_warnings = warnings.to_vec();
        self.main_config = main.map(Path::to_path_buf);
        self.refresh_title();
    }

    /// Sets the title the mistakes of the configuration and the missing font families
    /// make. The window is only touched when the title changes.
    fn refresh_title(&mut self) {
        let title = window_title_with_fonts(
            &self.config_warnings,
            &self.missing_fonts,
            self.main_config.as_deref(),
        );
        // Without anything wrong to tell, the window has the title of its active tab.
        let title = match self.tabs.active().map(|session| session.label()) {
            Some(label)
                if self.config_warnings.is_empty()
                    && self.missing_fonts.is_empty()
                    && !label.is_empty() =>
            {
                label.to_string()
            }
            _ => title,
        };
        if title != self.title {
            self.window.set_title(&title);
            self.title = title;
        }
    }

    /// Shows in the notice the sequence that waits, or what else there is to show, and
    /// asks for a frame when it changed. The renderer only gets a new notice.
    fn refresh_notice(&mut self) {
        self.notices.set_sequence(self.sequencer.pending_text());
        let current = self.notices.current().map(str::to_string);
        if current != self.shown_notice {
            self.renderer.set_notice(current.as_deref());
            self.shown_notice = current;
            self.window.request_redraw();
        }
    }

    /// Takes the brief notice away when its time is up. Gives when it runs out next, if
    /// there is one.
    /// Draws the content held back by a synchronized update once its limit passes.
    fn advance_sync(&mut self) -> Option<Instant> {
        if !self.terminal_held {
            return None;
        }
        let deadline = self.sync.deadline(Instant::now());
        if deadline.is_none() {
            self.window.request_redraw();
        }
        deadline
    }

    fn advance_notice(&mut self) -> Option<Instant> {
        if self.notices.expire(Instant::now()) {
            self.refresh_notice();
        }
        self.notices.deadline()
    }

    /// Applies the difference between the settings in use and `new`, and keeps `new`.
    ///
    /// Only what changed is touched: the glyph atlas is built again only with the font
    /// size. The window keeps its size; the grid gains or loses cells.
    fn apply_settings(&mut self, new: Settings) -> Changes {
        let changes = self.settings.diff(&new);
        if changes.is_empty() {
            return changes;
        }
        if changes.font_family {
            // A new family may have another cell size: the font is loaded at the new size
            // and brings the features along.
            match load_font(&new, self.window.scale_factor()) {
                Ok((font, missing)) => {
                    self.renderer.set_font(font);
                    self.missing_fonts = missing;
                    self.refresh_title();
                }
                Err(error) => tracing::warn!(%error, "keeping the font in use"),
            }
            self.share_cell_pixels();
        } else {
            if changes.font_metrics {
                self.renderer
                    .set_font_metrics(new.line_height, new.letter_spacing_pt);
            }
            if changes.font_size {
                self.renderer.set_font_size(new.font_size_pt);
            }
            if changes.font_weight {
                self.renderer.set_font_weights(new.font_weights);
            }
            if changes.font_size || changes.font_metrics || changes.font_weight {
                self.share_cell_pixels();
            }
            if changes.font_features {
                self.renderer.set_font_features(&new.font_features);
            }
        }
        if changes.ligatures_cursor {
            self.renderer
                .set_break_at_cursor(new.break_ligatures_at_cursor);
        }
        if changes.colors {
            self.renderer.set_colors(
                new.background,
                new.foreground,
                new.cursor,
                new.palette.clone(),
            );
            self.renderer.set_selection_color(new.selection);
            self.renderer.set_search_colors(new.search.0, new.search.1);
            self.renderer.set_tab_activity_color(new.tab_activity);
            self.renderer.set_tab_bar_style(new.tab_bar_style);
            let colors = (color_bytes(new.foreground), color_bytes(new.background));
            self.each_terminal(|terminal| terminal.set_default_colors(colors.0, colors.1));
        }
        if changes.padding {
            self.renderer.set_padding_pt(new.padding_pt);
        }
        if changes.opacity {
            self.renderer.set_opacity(new.opacity);
            if new.transparent() != self.settings.transparent() {
                self.window.set_transparent(new.transparent());
            }
        }
        if changes.colors || changes.opacity {
            appearance::set_background(&self.window, new.background, new.opacity);
        }
        if changes.blur {
            appearance::set_blur(&self.window, new.blur);
        }
        if changes.scrollback {
            self.each_terminal(|terminal| {
                terminal.set_scrollback_lines(new.scrollback_lines);
                terminal.set_scrollback_limit(new.scrollback_limit);
            });
        }
        if changes.cursor_style {
            self.each_terminal(|terminal| terminal.set_default_cursor_style(new.cursor_style));
            self.restart_blink();
        }
        if changes.blink_style {
            // The cursor goes back to full size, so no transition of the old style
            // runs on with the time of the new one.
            self.renderer.set_blink_style(new.blink_style);
            self.blink.set_transition(blink_transition(new.blink_style));
            self.restart_blink();
        }
        if changes.font_size
            || changes.font_metrics
            || changes.font_weight
            || changes.font_family
            || changes.padding
        {
            self.update_min_window_size();
            self.update_grid(self.window.inner_size());
        }
        let relayout = changes.panes || changes.colors;
        self.settings = new;
        if relayout {
            self.layout_panes();
        }
        if changes.sidebar_visible {
            self.set_sidebar_hidden(!self.settings.sidebar_visible);
        }
        if changes.tab_title && self.update_tab_titles() {
            self.refresh_tab_bar();
        }
        if changes.tab_min_width {
            self.reveal_active_tab();
            self.refresh_tab_bar();
        }
        if changes.keybinds {
            // The table has changed: the steps waiting may not exist any more.
            self.cancel_sequence();
            // The shortcuts the tabs show too.
            self.refresh_tab_bar();
        }
        self.window.request_redraw();
        changes
    }

    /// Draws what changed in the terminal.
    fn redraw(&mut self) {
        let started = Instant::now();
        // The echo of a typed key, or a new size, does not wait for the refresh.
        let urgent = self.latency.output().is_some() || self.size_changed;
        if !self.pacer.may_draw(started, urgent) {
            return;
        }
        // Entering full screen, the window has its new size before its event arrives:
        // a frame drawn now would have the old one and show small in the corner until
        // the next. Only when it grows: leaving full screen, a small frame drawn before
        // the system's animation shows as a cut, and the big one is what it animates.
        let size = self.window.inner_size();
        if grew(self.renderer.surface_size(), (size.width, size.height)) {
            self.sync_size();
        }
        // The layer is placed from the bottom of the window: a new size moves it.
        if self.size_changed {
            self.leave_cursor_layer();
        }
        self.size_changed = false;
        // The panes without the focus first, each with its own terminal (H13.1).
        let others: Vec<(SessionId, SharedTerminal)> = self
            .tabs
            .active()
            .map(|tab| {
                let focused = tab.tree.focused();
                tab.sessions()
                    .filter(|session| session.id != focused)
                    .map(|session| (session.id, Arc::clone(&session.terminal)))
                    .collect()
            })
            .unwrap_or_default();
        let several = !others.is_empty();
        for (id, terminal) in others {
            self.renderer.update_pane(id, &mut lock(&terminal));
        }
        // The terminal is locked only while the instances are built, not while the
        // frame is presented, so the reader thread never waits for the display.
        let cursor = {
            let mut terminal = lock(&self.terminal);
            let size = (terminal.rows(), terminal.cols());
            if size != self.grid && several {
                // Among panes the size is the one of its pane: a program that changes
                // the columns (DECCOLM) does not move the others.
                terminal.resize(self.grid.0, self.grid.1);
            } else if size != self.grid {
                // A program can change the columns (DECCOLM) without the window changing;
                // the renderer and the shell follow before the frame is built.
                self.renderer.resize_grid(size.0, size.1);
                if let Some(session) = self.tabs.active_mut() {
                    if let Err(error) = session.pty.resize(pty_size(size.0, size.1)) {
                        tracing::warn!(%error, "failed to resize the shell's terminal");
                    }
                    session.grid = size;
                }
                self.grid = size;
                tracing::info!(
                    rows = size.0,
                    cols = size.1,
                    "terminal size changed by the program"
                );
            }
            let now = Instant::now();
            self.sync.observe(terminal.synchronized(), now);
            self.terminal_held = !self.sync.may_draw(now);
            self.renderer.set_terminal_held(self.terminal_held);
            self.renderer.update(&mut terminal);
            terminal.cursor()
        };
        // The cursor of this frame is not the one the layer shows: back to the grid,
        // which draws it in this same frame.
        if self.cursor_in_layer.is_some() && self.renderer.cursor_layer() != self.cursor_in_layer {
            self.leave_cursor_layer();
        }
        self.place_ime(cursor);
        if self.modifiers.super_key() {
            // The text under the pointer may have changed with the output.
            self.update_link();
        }
        let built = Instant::now();
        self.window.pre_present_notify();
        let output = self.latency.output();
        if !self.renderer.present() {
            self.window.request_redraw();
            return;
        }
        let now = Instant::now();
        if let Some(output) = output
            && now.saturating_duration_since(output) >= latency::SLOW
        {
            latency::slow_frame(
                self.last_present
                    .map(|last| output.saturating_duration_since(last)),
                self.key_showed_cursor,
                started.saturating_duration_since(output),
                built - started,
                self.renderer.last_acquire(),
                now - built,
            );
        }
        self.last_present = Some(now);
        self.pacer.presented(now);
        if self.latency.presented(now) && self.latency.report_due() {
            self.latency.report();
        }
    }

    /// Folds the sidebar to its column of icons, or unfolds it, gliding.
    fn toggle_sidebar(&mut self) {
        if self.dock.hidden() {
            // Hidden by the configuration it only peeks (H9.8 R8).
            return;
        }
        let now = Instant::now();
        self.rename_peek = false;
        if let Some(peek) = self.peek_width.take() {
            // Peeking, it unfolds for real from where it peeks: the terminal takes its
            // new size once, when it gets there (H9.2 R8).
            let peeked = peek.value(now);
            self.peek.end();
            self.renderer.set_sidebar_overlay(None);
            if peeked > self.sidebar.min() {
                self.sidebar.set(peeked);
                let expanded = self.sidebar.expanded();
                self.sidebar
                    .animate_to(expanded, now, self.settings.sidebar_animation);
                self.step_sidebar(now);
                return;
            }
        }
        self.sidebar.toggle(now, self.settings.sidebar_animation);
        self.step_sidebar(now);
    }

    /// The configuration hides or shows the sidebar: it glides to nothing or back to its
    /// width, and the terminal takes its new size once, at the end. A peek ends at once,
    /// and the name of a window being edited is kept.
    fn set_sidebar_hidden(&mut self, hidden: bool) {
        if self.renaming.as_ref().and_then(Renaming::window).is_some() {
            self.finish_rename();
        }
        self.rename_peek = false;
        self.peek.end();
        self.peek_width = None;
        self.renderer.set_sidebar_overlay(None);
        self.renderer.set_sidebar_toggle(!hidden);
        let now = Instant::now();
        let shown = self.sidebar.value(now);
        if self
            .dock
            .set_hidden(hidden, shown, now, self.settings.sidebar_animation)
        {
            self.step_sidebar(now);
        }
        self.refresh_tab_bar();
    }

    /// The shortcut of `peek_sidebar` went down: the folded sidebar opens over the
    /// terminal, which keeps its size, until the shortcut goes up. Unfolded, or with its
    /// edge held, it does nothing.
    fn start_peek(&mut self) {
        let Some((key, mods)) = self.pressed_key else {
            return;
        };
        let shown = self.dock.hidden() || self.sidebar.folded();
        if !shown || self.sidebar_drag || !self.peek.start(key, mods) {
            return;
        }
        if self.rename_peek {
            // It already peeks for the name being edited.
            return;
        }
        self.open_peek(self.sidebar.expanded());
    }

    /// The sidebar peeks `width` wide, gliding from where a peek that is closing is, or
    /// from folded (from nothing when the configuration hides it).
    fn open_peek(&mut self, width: f32) {
        let now = Instant::now();
        let min = if self.dock.hidden() {
            0.0
        } else {
            self.sidebar.min()
        };
        let mut peek = self.peek_width.unwrap_or_else(|| {
            SidebarWidth::restored(min, self.sidebar.max(), self.sidebar.expanded(), true)
        });
        peek.animate_to(width, now, self.settings.sidebar_animation);
        self.peek_width = Some(peek);
        self.step_peek(now);
    }

    /// Whether something holds the sidebar peeking: the shortcut, or a name being edited
    /// in it.
    fn peek_held(&self) -> bool {
        self.peek.is_active() || self.rename_peek
    }

    /// The name edited in the peeking sidebar is no longer: unless the shortcut still
    /// holds it, the sidebar closes.
    fn release_rename_peek(&mut self) {
        if self.rename_peek && self.renaming.as_ref().and_then(Renaming::window).is_none() {
            self.rename_peek = false;
            if !self.peek.is_active() {
                self.close_peek();
            }
        }
    }

    /// The peek is over (a window was chosen or opened, the focus went away): the sidebar
    /// closes over the terminal, gliding.
    fn end_peek(&mut self) {
        if self.peek.end() {
            self.close_peek();
        }
    }

    /// The sidebar no longer peeks: it glides back to folded. A name being edited in it
    /// keeps it open.
    fn close_peek(&mut self) {
        if self.rename_peek {
            return;
        }
        let now = Instant::now();
        if let Some(width) = &mut self.peek_width {
            let min = width.min();
            width.animate_to(min, now, self.settings.sidebar_animation);
        }
        self.step_peek(now);
    }

    /// A key went up: the one that holds the sidebar ends the peek.
    fn key_released(&mut self, key: PhysicalKey) {
        if self.peek.key_released(key) {
            self.close_peek();
        }
    }

    /// The modifiers changed: one of the shortcut that went up ends the peek.
    fn peek_modifiers(&mut self) {
        if self.peek.modifiers_changed(self.key_modifiers().into()) {
            self.close_peek();
        }
    }

    /// Gives the renderer the width the sidebar peeks with at `now`. Once closed, it is
    /// drawn as wide as it is again.
    fn step_peek(&mut self, now: Instant) {
        let Some(width) = self.peek_width else {
            return;
        };
        if !width.animating(now) && !self.peek_held() {
            self.peek_width = None;
            self.renderer.set_sidebar_overlay(None);
        } else {
            self.renderer.set_sidebar_overlay(Some(width.value(now)));
        }
        self.update_bar_hover();
        self.window.request_redraw();
    }

    /// Moves the peeking sidebar one frame along its glide. Returns when the next frame
    /// is due, or `None` when it does not move.
    fn advance_peek(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let width = self.peek_width.as_mut()?;
        if !width.animating(now) {
            if width.settle(now) {
                self.step_peek(now);
            }
            return None;
        }
        self.step_peek(now);
        Some(now + BAR_SCROLL_FRAME)
    }

    /// Gives the renderer the width of the sidebar at `now`. When it stops moving, the
    /// terminal takes its new size, once.
    fn step_sidebar(&mut self, now: Instant) {
        self.renderer.set_sidebar(self.docked_width(now));
        self.update_bar_hover();
        self.window.request_redraw();
        if !self.sidebar.animating(now) && !self.dock.animating(now) {
            self.sidebar.settle(now);
            self.dock.settle(now);
            self.sidebar_settled();
        }
    }

    /// The width the sidebar takes in the window at `now`, in points: none while the
    /// configuration hides it.
    fn docked_width(&self, now: Instant) -> f32 {
        self.dock.value(self.sidebar.value(now), now)
    }

    /// The sidebar has its width: the terminal, the PTY and the smallest window follow.
    fn sidebar_settled(&mut self) {
        self.update_min_window_size();
        self.sync_size();
    }

    /// Moves the sidebar one frame along its glide. Returns when the next frame is due,
    /// or `None` when it does not move.
    fn advance_sidebar(&mut self) -> Option<Instant> {
        let now = Instant::now();
        if !self.sidebar.animating(now) && !self.dock.animating(now) {
            let settled = self.sidebar.settle(now);
            if self.dock.settle(now) || settled {
                self.step_sidebar(now);
            }
            return None;
        }
        self.step_sidebar(now);
        Some(now + BAR_SCROLL_FRAME)
    }

    /// The pointer moved with the edge of the sidebar held: the sidebar follows it,
    /// within its limits. The terminal keeps its size until the button goes up.
    fn drag_sidebar(&mut self) {
        let width = self.position.0 as f32 / self.window.scale_factor() as f32;
        self.sidebar.set(width);
        self.renderer.set_sidebar(self.sidebar.target());
        self.update_bar_hover();
        self.window.request_redraw();
    }

    /// Whether the pointer is on the edge of the sidebar, below the tab bar, where it
    /// can be dragged.
    fn pointer_on_edge(&self) -> bool {
        // Peeking, the width does not change: the edge does not move.
        // Hidden, there is no edge to drag (H9.8 R3).
        self.pointer_inside
            && !self.dock.hidden()
            && self.peek_width.is_none()
            && self.position.1 >= f64::from(self.renderer.tab_bar_height())
            && on_sidebar_edge(
                self.position.0 as f32,
                self.renderer.sidebar_width() as f32,
                self.window.scale_factor() as f32,
            )
    }

    /// Shows the cursor that resizes while the pointer is on the edge of the sidebar or
    /// on a line between panes, or one of them is dragged.
    fn update_edge_cursor(&mut self) {
        let resize = |direction| match direction {
            Direction::Right => CursorIcon::ColResize,
            Direction::Down => CursorIcon::RowResize,
        };
        let on_edge = if self.sidebar_drag || self.pointer_on_edge() {
            Some(CursorIcon::ColResize)
        } else if let Some(drag) = &self.pane_drag {
            Some(match drag.lines.as_slice() {
                [(divider, _)] => resize(divider.direction()),
                _ => CursorIcon::Move,
            })
        } else {
            self.divider_under_pointer()
                .map(|divider| resize(divider.direction()))
        };
        self.on_edge = on_edge;
        self.refresh_pointer_icon();
    }

    /// Gives the pointer the shape of what is under it (H8.11 R6).
    fn refresh_pointer_icon(&mut self) {
        let over_pane = self.pointer_inside
            && !self.on_sidebar()
            && !self.on_tab_bar()
            && self.pane_under_pointer().is_some();
        let icon = pointer_icon(self.on_edge, self.link.is_some(), over_pane);
        if icon != self.pointer_icon {
            self.pointer_icon = icon;
            self.window.set_cursor(icon);
        }
    }

    /// The line between two panes of the active tab under the pointer, which can be
    /// dragged (H13.2 R5).
    fn divider_under_pointer(&self) -> Option<Divider> {
        if !self.pointer_inside || self.on_sidebar() || self.on_tab_bar() {
            return None;
        }
        let tab = self.tabs.active().filter(|tab| tab.panes() > 1)?;
        let (gap, _) = self.pane_room();
        let grab = SIDEBAR_EDGE_GRAB_PT * self.window.scale_factor() as f32;
        let point = (self.position.0 as f32, self.position.1 as f32);
        tab.tree.divider_at(self.terminal_area(), gap, point, grab)
    }

    /// Starts dragging `dividers` with `button`, from where the pointer is.
    fn start_pane_drag(&mut self, dividers: Vec<Divider>, button: MouseButton) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let area = self.terminal_area();
        let (gap, _) = self.pane_room();
        let lines: Vec<(Divider, f32)> = dividers
            .into_iter()
            .filter_map(|divider| {
                let at = tab.tree.divider_position(&divider, area, gap)?;
                Some((divider, at))
            })
            .collect();
        if lines.is_empty() {
            return;
        }
        self.close_search();
        self.pane_glide = None;
        self.pane_drag = Some(PaneDrag {
            lines,
            start: self.position,
            button,
        });
        self.update_edge_cursor();
    }

    /// The pointer moved with lines between panes held: each moves as much as the
    /// pointer, as far as the panes on both sides fit (H13.2 R6, R7).
    fn drag_pane_divider(&mut self) {
        let Some(drag) = &self.pane_drag else {
            return;
        };
        let moved = (
            (self.position.0 - drag.start.0) as f32,
            (self.position.1 - drag.start.1) as f32,
        );
        let targets: Vec<(Divider, f32)> = drag
            .lines
            .iter()
            .map(|(divider, from)| {
                let by = match divider.direction() {
                    Direction::Right => moved.0,
                    Direction::Down => moved.1,
                };
                (divider.clone(), from + by)
            })
            .collect();
        self.move_pane_dividers(&targets);
    }

    /// Moves each line to its position, as far as the panes fit, and gives each pane the
    /// grid of its new size right away (H13.2 R8).
    fn move_pane_dividers(&mut self, targets: &[(Divider, f32)]) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let area = self.terminal_area();
        let (gap, _) = self.pane_room();
        let fits = |rect: bamboo_ui::Rect| {
            let (rows, cols) = self.pane_grid(rect);
            rows >= MIN_PANE_ROWS && cols >= MIN_PANE_COLS
        };
        let mut tree = tab.tree.clone();
        let mut moved = false;
        for (divider, position) in targets {
            moved |= tree.drag(divider, area, gap, *position, fits);
        }
        if !moved {
            return;
        }
        if let Some(tab) = self.tabs.active_mut() {
            tab.tree = tree;
        }
        self.layout_panes();
    }

    /// The lines between panes are let go.
    fn end_pane_drag(&mut self) {
        if self.pane_drag.take().is_some() {
            self.update_edge_cursor();
        }
    }

    /// Whether the modifier that resizes the pane under the pointer is held, and no
    /// other: `cmd` on macOS, `alt` on Linux (H13.2 R11).
    fn resize_modifier(&self) -> bool {
        let mods = self.modifiers;
        let (wanted, other) = if cfg!(target_os = "macos") {
            (mods.super_key(), mods.alt_key())
        } else {
            (mods.alt_key(), mods.super_key())
        };
        wanted && !other && !mods.control_key() && !mods.shift_key()
    }

    /// The pane under the pointer, when the active tab has more than one and the
    /// pointer is on the terminal: the one the modifier resizes.
    fn resizable_pane_under_pointer(&self) -> Option<SessionId> {
        if !self.pointer_inside || self.on_sidebar() || self.on_tab_bar() {
            return None;
        }
        self.tabs.active().filter(|tab| tab.panes() > 1)?;
        self.pane_under_pointer()
    }

    /// The lines on the edges of the pane `id` nearest to the pointer.
    fn edge_dividers_under_pointer(&self, id: SessionId) -> Vec<Divider> {
        let Some(tab) = self.tabs.active() else {
            return Vec::new();
        };
        let (gap, _) = self.pane_room();
        let point = (self.position.0 as f32, self.position.1 as f32);
        tab.tree
            .edge_dividers(id, self.terminal_area(), gap, point)
            .into_iter()
            .flatten()
            .collect()
    }

    /// The wheel with the modifier over a pane moves its nearest lines with the fingers:
    /// the vertical one sideways, the horizontal one up and down (H13.2 R11).
    fn resize_with_wheel(&mut self, id: SessionId, delta: MouseScrollDelta) {
        let (dx, dy) = match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                let metrics = self.renderer.cell_metrics();
                (x * metrics.width as f32, y * metrics.height as f32)
            }
            MouseScrollDelta::PixelDelta(position) => (position.x as f32, position.y as f32),
        };
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let area = self.terminal_area();
        let (gap, _) = self.pane_room();
        let targets: Vec<(Divider, f32)> = self
            .edge_dividers_under_pointer(id)
            .into_iter()
            .filter_map(|divider| {
                let by = match divider.direction() {
                    Direction::Right => dx,
                    Direction::Down => dy,
                };
                let at = tab.tree.divider_position(&divider, area, gap)?;
                (by != 0.0).then_some((divider, at + by))
            })
            .collect();
        self.move_pane_dividers(&targets);
    }

    /// The display's scale factor changed: rebuild the font and recompute the grid.
    ///
    /// The window keeps its size; the grid gets more or fewer cells instead.
    fn scale_factor_changed(&mut self, scale_factor: f64) {
        self.leave_cursor_layer();
        self.renderer.set_scale_factor(scale_factor);
        self.share_cell_pixels();
        self.update_min_window_size();
        self.sync_size();
    }

    /// Reconfigures the surface and the grid from the window's current physical size.
    /// Fits the bar again when the window is in or out of full screen after its last
    /// resize: leaving full screen with its green button, winit tells it only once the
    /// animation is over, after the window got its size, and the buttons would get no
    /// room.
    fn check_title_buttons(&mut self) {
        if title_buttons_pt(&self.window) != self.title_buttons {
            self.sync_size();
        }
    }

    /// Saves the size and the place of the window, unless it is in full screen, and the
    /// width of the sidebar, for the next time a window opens (H9.6, H9.9).
    fn save_window(&self) {
        let scale_factor = self.window.scale_factor();
        let (window, position) = if self.window.fullscreen().is_none() {
            let size = self.window.inner_size().to_logical::<f32>(scale_factor);
            // The place the system gives, or the one there was when it gives none.
            let position = self
                .window
                .outer_position()
                .ok()
                .map_or(self.saved.position, |at| {
                    let at = at.to_logical::<f32>(scale_factor);
                    Some((at.x, at.y))
                });
            (Some((size.width, size.height)), position)
        } else {
            // In full screen, what was saved before stays (H9.6 R5, H9.9 R2).
            (self.saved.window, self.saved.position)
        };
        state::save(&SavedState {
            window,
            position,
            sidebar_width: Some(self.sidebar.expanded()),
            sidebar_folded: Some(self.sidebar.folded()),
        });
    }

    /// Saves the window and, with `window-save-state = always`, its spaces and tabs:
    /// what Bamboo does when it ends.
    fn save_state(&self) {
        self.save_window();
        self.save_session();
    }

    /// What a program running in the foreground of any tab of any space is, to ask
    /// before the window closes with them (H12.5 R2).
    fn running_programs(&self) -> Vec<bamboo_pty::ForegroundProcess> {
        let active = self.windows.active_index();
        (0..self.windows.len())
            .filter_map(|index| {
                let slot = self.windows.get(index)?;
                Some(if index == active {
                    &self.tabs
                } else {
                    &slot.tabs
                })
            })
            .flat_map(|tabs| tabs.iter())
            .flat_map(Tab::running)
            .collect()
    }

    /// Brings the window to the front, out of the Dock if it was minimized (H12.5 R7).
    fn bring_to_front(&self) {
        self.window.set_minimized(false);
        self.window.focus_window();
    }

    /// With `window-save-state = always`, saves the windows and their tabs for the next
    /// time Bamboo opens; otherwise, or with no tab left, removes what was saved (H11.3).
    fn save_session(&self) {
        if self.settings.save_state != bamboo_config::SaveState::Always || self.tabs.is_empty() {
            session_state::remove();
            return;
        }
        let active = self.windows.active_index();
        let windows = (0..self.windows.len())
            .filter_map(|index| {
                let slot = self.windows.get(index)?;
                // The tabs of the window shown are in `tabs`, not in its slot.
                let tabs = if index == active {
                    &self.tabs
                } else {
                    &slot.tabs
                };
                Some(SavedWindow {
                    name: slot.name.clone(),
                    icon: SIDEBAR_ICON_COLORS
                        .iter()
                        .position(|color| *color == slot.icon)
                        .unwrap_or(0),
                    active_tab: tabs.active_index(),
                    tabs: tabs
                        .iter()
                        .map(|session| SavedTab {
                            dir: self.session_directory(session),
                            name: session.name.clone(),
                        })
                        .collect(),
                })
            })
            .collect();
        session_state::save(&SavedSession {
            windows,
            active_window: active,
        });
    }

    /// The folder a tab is in: the last one its shell said with `OSC 7`, if it is on
    /// this machine, or the one the system gives of its shell.
    fn session_directory(&self, session: &Session) -> Option<PathBuf> {
        let osc = session.terminal.lock().current_directory().cloned();
        osc.filter(|dir| directory::is_local(&dir.host, &self.places.hostname))
            .map(|dir| dir.path)
            .or_else(|| session.pty.cwd())
    }

    /// Opens again the windows and tabs saved when Bamboo last closed. The shell already
    /// started goes to the tab that was active; the others start in their folders, or
    /// where `working-directory` says when a folder is gone. A tab whose shell does not
    /// start is left out, and a window left without tabs too.
    fn restore_session(&mut self, saved: SavedSession) {
        let mut first = self.tabs.remove(0);
        let mut windows: Tabs<WindowSlot> = Tabs::default();
        let mut active_window = 0;
        for (window_index, window) in saved.windows.into_iter().enumerate() {
            let id = self.next_window;
            self.next_window += 1;
            let mut slot = WindowSlot::new(id, None);
            slot.icon = SIDEBAR_ICON_COLORS[window.icon % SIDEBAR_ICON_COLORS.len()];
            slot.name = window.name;
            let mut active_tab = 0;
            for (tab_index, tab) in window.tabs.into_iter().enumerate() {
                let was_active =
                    window_index == saved.active_window && tab_index == window.active_tab;
                let started = if was_active { first.take() } else { None };
                let session = match started {
                    Some(session) => Some(session),
                    None => {
                        let cwd = tab.dir.filter(|dir| is_dir(dir)).or_else(|| {
                            directory::choose(
                                &self.settings.working_directory,
                                None,
                                &self.places.env(),
                                &is_dir,
                            )
                        });
                        self.spawn_session_in(cwd).map(Tab::new)
                    }
                };
                let Some(mut session) = session else {
                    continue;
                };
                session.name = tab.name;
                // Shown when its window is opened; until then its prompt is not news.
                session.restored = true;
                let index = slot.tabs.push(session);
                if tab_index == window.active_tab {
                    active_tab = index;
                }
            }
            if slot.tabs.is_empty() {
                continue;
            }
            slot.tabs.activate(active_tab);
            let index = windows.push(slot);
            if window_index == saved.active_window {
                active_window = index;
            }
        }
        if windows.is_empty() {
            // Nothing could be opened: the window opens as it does without a session.
            if let Some(first) = first {
                self.tabs = Tabs::new(first);
            }
            return;
        }
        windows.activate(active_window);
        self.tabs = windows
            .active_mut()
            .map(|slot| std::mem::take(&mut slot.tabs))
            .unwrap_or_default();
        self.windows = windows;
        self.enter_window();
    }

    fn sync_size(&mut self) {
        self.size_changed = true;
        self.update_refresh();
        let size = self.window.inner_size();
        self.renderer.resize(size.width, size.height);
        // Full screen has no buttons to leave room for, and the tab bar may have
        // changed height, which is the narrowest the sidebar gets.
        self.title_buttons = title_buttons_pt(&self.window);
        self.renderer.set_title_buttons(self.title_buttons);
        let min = self.renderer.tab_bar_height() as f32 / self.window.scale_factor() as f32;
        self.sidebar.set_limits(min, SIDEBAR_WIDTH_PT);
        let now = Instant::now();
        if !self.sidebar.animating(now) && !self.dock.animating(now) && !self.sidebar_drag {
            self.renderer.set_sidebar(self.docked_width(now));
        }
        self.update_grid(size);
        // The row of tabs and the column of windows may have less to scroll now.
        self.refresh_tab_bar();
        self.limit_sidebar_scroll();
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
        let before = self.grid;
        // Only the active tab: the others take the size when they are shown again.
        self.layout_panes();
        if self.grid != before {
            tracing::info!(rows = self.grid.0, cols = self.grid.1, "terminal resized");
        }
    }

    /// Where the terminal goes in the window, in physical pixels: right of the sidebar
    /// and below the tab bar. Its panes share it (H13.1).
    fn terminal_area(&self) -> bamboo_ui::Rect {
        let size = self.window.inner_size();
        let left = self.renderer.sidebar_width() as f32;
        let top = self.renderer.tab_bar_height() as f32;
        bamboo_ui::Rect {
            x: left,
            y: top,
            width: (size.width as f32 - left).max(0.0),
            height: (size.height as f32 - top).max(0.0),
        }
    }

    /// The room around each pane and the width of its border, in physical pixels.
    fn pane_room(&self) -> (f32, f32) {
        let scale = self.window.scale_factor() as f32;
        let style = self.settings.panes;
        let border = if style.border {
            (style.width_pt * scale).round().max(1.0)
        } else {
            0.0
        };
        ((style.gap_pt * scale).round(), border)
    }

    /// The rows and the columns of a pane whose outer edge is `rect`.
    fn pane_grid(&self, rect: bamboo_ui::Rect) -> (usize, usize) {
        let (_, border) = self.pane_room();
        let content = rect.inset(border);
        grid_dimensions(
            (content.width as u32, content.height as u32),
            self.renderer.cell_metrics(),
            self.renderer.padding(),
        )
    }

    /// Places the panes of the active tab (H13.1): each takes its part of the terminal,
    /// its grid, the size of its terminal and its shell, and its border. The grid of the
    /// focused pane is the one the pointer and the keys work on.
    fn layout_panes(&mut self) {
        let size = self.window.inner_size();
        // A minimized window reports a zero size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        let area = self.terminal_area();
        let (gap, border) = self.pane_room();
        let padding = self.renderer.padding();
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let focused = tab.tree.focused();
        let rects = tab.tree.rects(area, gap);
        let mut layouts = Vec::with_capacity(rects.len());
        for &(id, rect) in &rects {
            let content = rect.inset(border);
            let (rows, cols) = self.pane_grid(rect);
            // The renderer counts from the edge of the sidebar, which can glide.
            layouts.push(PaneLayout {
                id,
                origin: (
                    (content.x - area.x).round() as u32 + padding.0,
                    content.y.round() as u32 + padding.1,
                ),
                rows,
                cols,
            });
        }
        self.pane_rects = rects;
        if let Some(tab) = self.tabs.active_mut() {
            for layout in &layouts {
                if let Some(session) = tab.session_mut(layout.id) {
                    session.resize((layout.rows, layout.cols));
                }
            }
        }
        self.renderer.set_panes(&layouts, focused);
        self.paint_panes(Instant::now());
        if let Some(layout) = layouts.iter().find(|layout| layout.id == focused) {
            self.grid = (layout.rows, layout.cols);
        }
        self.window.request_redraw();
    }

    /// Gives the renderer the borders of the panes and, while they glide, the part of
    /// each that is drawn. Returns whether they still glide.
    fn paint_panes(&mut self, now: Instant) -> bool {
        let area = self.terminal_area();
        let (_, border) = self.pane_room();
        let style = self.settings.panes;
        let (active, inactive) = self
            .renderer
            .pane_border_colors(style.color, style.inactive);
        let radius = style.radius_pt * self.window.scale_factor() as f32;
        let focused = self.tabs.active().map(|tab| tab.tree.focused());
        let progress = self.pane_glide.as_ref().map(|glide| glide.progress(now));
        if progress.is_some_and(|progress| progress >= 1.0) {
            self.pane_glide = None;
        }
        let glide = self.pane_glide.as_ref();
        let progress = progress.unwrap_or(1.0);
        // The renderer counts from the edge of the sidebar, which can glide.
        let relative = |rect: bamboo_ui::Rect| [rect.x - area.x, rect.y, rect.width, rect.height];
        let frame = |rect: bamboo_ui::Rect, color| PaneFrame {
            rect: relative(rect),
            color,
            width: border,
            radius,
        };
        let mut frames = Vec::new();
        let mut clips = Vec::new();
        for &(id, to) in &self.pane_rects {
            let rect = glide.map_or(to, |glide| glide.place(id, to, progress));
            if border > 0.0 && rect.width > 2.0 * border && rect.height > 2.0 * border {
                let color = if Some(id) == focused {
                    active
                } else {
                    inactive
                };
                frames.push(frame(rect, color));
            }
            if glide.is_some() {
                clips.push((id, relative(rect.inset(border))));
            }
        }
        if let Some(gone) = glide.and_then(|glide| glide.gone) {
            let rect = gone.lerp(gone.shrunk(), progress);
            if border > 0.0 && rect.width > 2.0 * border && rect.height > 2.0 * border {
                frames.push(frame(rect, inactive));
            }
        }
        self.renderer.set_pane_frames(&frames);
        self.renderer.set_pane_clips(&clips);
        self.pane_glide.is_some()
    }

    /// Moves the gliding panes on; gives when the next frame of it is due.
    pub fn advance_pane_glide(&mut self) -> Option<Instant> {
        self.pane_glide.as_ref()?;
        let now = Instant::now();
        let gliding = self.paint_panes(now);
        self.window.request_redraw();
        gliding.then(|| now + BAR_SCROLL_FRAME)
    }

    /// The pane of the active tab under the pointer, if it is on the terminal.
    fn pane_under_pointer(&self) -> Option<SessionId> {
        let tab = self.tabs.active()?;
        let (gap, _) = self.pane_room();
        let point = (self.position.0 as f32, self.position.1 as f32);
        tab.tree.pane_at(self.terminal_area(), gap, point)
    }

    /// Splits the focused pane: `None` along its longer side (H13.1 R1). The new pane
    /// starts its shell in the directory of the focused one and gets the focus.
    fn split_pane(&mut self, direction: Option<Direction>) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let area = self.terminal_area();
        let (gap, _) = self.pane_room();
        let id = self.next_session;
        let mut tree = tab.tree.clone();
        let fits = |rect: bamboo_ui::Rect| {
            let (rows, cols) = self.pane_grid(rect);
            rows >= MIN_PANE_ROWS && cols >= MIN_PANE_COLS
        };
        let Ok(direction) = tree.split(id, direction, area, gap, fits) else {
            if let Some(duration) = self.settings.notice_duration {
                self.notices
                    .flash("Too small to split", Instant::now(), duration);
                self.refresh_notice();
            }
            return;
        };
        let cwd = self.start_directory(true);
        let Some(session) = self.spawn_session_in(cwd) else {
            return;
        };
        debug_assert_eq!(session.id, id);
        self.pane_drag = None;
        let old = self.tabs.active().map(|tab| tab.tree.focused());
        if let Some(tab) = self.tabs.active_mut() {
            tab.tree = tree;
            tab.add(session);
        }
        self.pane_glide = Some(PaneGlide {
            start: Instant::now(),
            from: self.pane_rects.clone(),
            grows: Some((id, direction)),
            gone: None,
        });
        self.pane_focus_moved(old);
    }

    /// Gives the focus to the pane next to the focused one on `side`, if there is one
    /// (H13.2 R2, R3).
    fn focus_pane_on(&mut self, side: PaneSide) {
        let side = match side {
            PaneSide::Left => Side::Left,
            PaneSide::Right => Side::Right,
            PaneSide::Up => Side::Up,
            PaneSide::Down => Side::Down,
        };
        let (gap, _) = self.pane_room();
        let area = self.terminal_area();
        if let Some(id) = self
            .tabs
            .active()
            .and_then(|tab| tab.tree.neighbor(area, gap, side))
        {
            self.focus_pane(id);
        }
    }

    /// Gives the focus to the pane `id` of the active tab, as a click on it does.
    fn focus_pane(&mut self, id: SessionId) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        let old = tab.tree.focused();
        if old == id || !tab.tree.focus(id) {
            return;
        }
        self.pane_focus_moved(Some(old));
    }

    /// The focus of the active tab went from the pane `old` (if it is still open) to
    /// another: what belonged to the old one ends, the new one is typed into, and the
    /// panes are placed again (their borders change color).
    fn pane_focus_moved(&mut self, old: Option<SessionId>) {
        self.cancel_sequence();
        self.latency.discard();
        self.close_search();
        self.cancel_preedit();
        if self.focused
            && let Some(old) = old
            && let Some(session) = self.tabs.active().and_then(|tab| tab.session(old))
        {
            report_focus(session, false);
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        self.terminal = Arc::clone(&tab.terminal);
        if self.focused {
            report_focus(tab, true);
        }
        self.sync.reset();
        self.pointer = Pointer::default();
        self.selector = Selector::default();
        self.link = None;
        self.layout_panes();
        self.refresh_tab_bar();
        self.restart_blink();
        self.window.request_redraw();
    }

    /// Closes the focused pane, asking first when a program runs in it; the last one
    /// closes the tab (H13.1 R6, R7).
    fn close_pane(&mut self) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        if tab.panes() == 1 {
            self.close_tab();
            return;
        }
        if closing::should_close(tab.pty.foreground_process(), dialog::confirm_close_pane) {
            let id = tab.tree.focused();
            self.remove_pane(id);
        }
    }

    /// Takes the pane `id` out of the active tab, which has others: its neighbor grows
    /// into its place, and its shell gets `SIGHUP` as the session goes.
    fn remove_pane(&mut self, id: SessionId) {
        let Some(tab) = self.tabs.active_mut() else {
            return;
        };
        let had_focus = tab.tree.focused() == id;
        let Some(session) = tab.remove(id) else {
            return;
        };
        // The line being dragged may be gone with the pane.
        self.pane_drag = None;
        drop(session);
        self.pane_glide = Some(PaneGlide {
            start: Instant::now(),
            from: self.pane_rects.clone(),
            grows: None,
            gone: self
                .pane_rects
                .iter()
                .find(|(pane, _)| *pane == id)
                .map(|(_, rect)| *rect),
        });
        if had_focus {
            self.pane_focus_moved(None);
        } else {
            self.layout_panes();
        }
    }

    /// Whether the cursor needs a timer: it is visible, blinks, and the window has focus.
    fn blink_active(&self) -> bool {
        if !self.focused {
            return false;
        }
        let terminal = lock(&self.terminal);
        terminal.cursor_visible() && terminal.cursor_style().blinking
    }

    /// Gives the renderer the cursor level, and asks for a frame when what it draws
    /// changed: the level of the expand style moves on every turn of the loop, and a
    /// frame for each one kept the main thread busy (between frames the pacer defers
    /// them, and each deferred one was asked for again at once).
    fn set_cursor_level(&mut self, level: f32) {
        if level != self.cursor_level {
            self.cursor_level = level;
            if self.renderer.set_cursor_level(level) {
                self.window.request_redraw();
            }
        }
    }

    /// Shows the cursor at full size and restarts the blink interval, so it does not
    /// blink while the user types or the program writes.
    fn restart_blink(&mut self) {
        self.leave_cursor_layer();
        self.blink.reset(Instant::now());
        self.set_cursor_level(1.0);
    }

    /// Hands the blinking cursor to its layer (H12.6): draws it there, starts the
    /// animation from the off phase and draws the grid without it. Returns whether it
    /// did; it does not when there is no layer or the cursor cannot be shown by one.
    fn enter_cursor_layer(&mut self) -> bool {
        if self.cursor_host.is_none()
            || self.pane_glide.is_some()
            || self.preedit.is_some()
            || self.terminal_held
        {
            return false;
        }
        let Some(layer) = self.renderer.cursor_layer() else {
            return false;
        };
        if !self.renderer.present_cursor_layer(layer.rect) {
            return false;
        }
        let Some(host) = &self.cursor_host else {
            return false;
        };
        host.show(
            layer.rect,
            self.window.scale_factor(),
            self.settings.blink_style,
            layer.horizontal,
        );
        self.renderer.set_cursor_in_layer(true);
        self.cursor_in_layer = Some(layer);
        self.window.request_redraw();
        true
    }

    /// Takes the cursor back from its layer to the grid, at full size, with the blink
    /// restarted. The layer hides before the next frame draws the cursor.
    fn leave_cursor_layer(&mut self) {
        if self.cursor_in_layer.take().is_none() {
            return;
        }
        if let Some(host) = &self.cursor_host {
            host.hide();
        }
        self.renderer.set_cursor_in_layer(false);
        self.blink.reset(Instant::now());
        self.set_cursor_level(1.0);
        self.window.request_redraw();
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
        if self.cursor_in_layer.is_some() {
            if active {
                // Core Animation blinks it: nothing to wake up for.
                return None;
            }
            self.leave_cursor_layer();
        }
        if active && !self.blink.expired(now) {
            // The first time it goes off, the layer takes it over.
            if self.blink.tick(now) && !self.blink.is_on() && self.enter_cursor_layer() {
                return None;
            }
        } else {
            self.blink.settle();
        }
        let level = self.blink.level(now);
        self.set_cursor_level(level);
        self.blink.deadline(active, now)
    }

    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.end_pane_drag();
            self.cancel_sequence();
            self.end_peek();
            self.cancel_preedit();
            if self.ime_paused {
                self.ime_paused = false;
                self.window.set_ime_allowed(true);
            }
        }
        let modes = lock(&self.terminal).input_modes();
        if let Some(report) = pointer::focus_bytes(focused, modes) {
            self.write_to_shell(report);
        }
        self.renderer.set_focused(focused);
        self.restart_blink();
        self.window.request_redraw();
    }

    /// Writes to the shell of the active tab. A line end in it means a command was
    /// entered, which ends the first prompt of the tab (its title).
    fn write_to_shell(&self, bytes: &[u8]) {
        if let Some(session) = self.tabs.active() {
            if bytes.iter().any(|&byte| byte == b'\r' || byte == b'\n') {
                session.entered.set(true);
            }
            session.write_all(bytes);
        }
    }

    /// The session `id` wrote output: its replies go to its shell, and the frame is drawn
    /// again only if it is the one shown.
    fn session_output(&mut self, id: SessionId) {
        let Some(index) = self.tabs.position(|tab| tab.contains(id)) else {
            self.background_output(id);
            return;
        };
        let now = Instant::now();
        let active = index == self.tabs.active_index();
        let mut marked = false;
        let mut focused = false;
        if let Some(tab) = self.tabs.get_mut(index) {
            focused = active && tab.tree.focused() == id;
            if let Some(session) = tab.session_mut(id) {
                // The flag goes down before the replies are taken, so a reply left by the
                // reader right after raises a new event instead of being lost.
                session.output_pending.store(false, Ordering::Release);
                session.flush_replies();
                session.title_due.get_or_insert(now + TITLE_DELAY);
            }
            if !active && !tab.activity && !tab.restored && activity::marks(now, tab.left_at) {
                tab.activity = true;
                marked = true;
            }
        }
        if focused {
            self.latency.output_arrived(now);
        }
        if marked {
            self.refresh_tab_bar();
        }
        if active {
            if focused {
                self.restart_blink();
            }
            self.window.request_redraw();
        }
    }

    /// A session of a window that is not shown wrote output: its replies go to its shell,
    /// its title is made again later, for the sidebar, and its tab and its window get the
    /// line of activity.
    fn background_output(&mut self, id: SessionId) {
        let now = Instant::now();
        for window in 0..self.windows.len() {
            let Some(slot) = self.windows.get_mut(window) else {
                continue;
            };
            let Some(index) = slot.tabs.position(|tab| tab.contains(id)) else {
                continue;
            };
            let mut marked = false;
            if let Some(tab) = slot.tabs.get_mut(index) {
                if let Some(session) = tab.session_mut(id) {
                    session.output_pending.store(false, Ordering::Release);
                    session.flush_replies();
                    session.title_due.get_or_insert(now + TITLE_DELAY);
                }
                if !tab.activity && !tab.restored && activity::marks(now, tab.left_at) {
                    tab.activity = true;
                    marked = true;
                }
            }
            if marked {
                self.refresh_sidebar();
            }
            return;
        }
    }

    /// Makes again the titles of the tabs of the windows not shown whose output has
    /// settled. Returns whether any changed, and when the next one is due.
    fn advance_background_titles(&mut self, now: Instant) -> (bool, Option<Instant>) {
        let mut changed = false;
        let mut next: Option<Instant> = None;
        for window in 0..self.windows.len() {
            let Some(slot) = self.windows.get_mut(window) else {
                continue;
            };
            for index in 0..slot.tabs.len() {
                let Some(tab) = slot.tabs.get_mut(index) else {
                    continue;
                };
                let (tab_changed, due) =
                    tab.advance_titles(&self.settings.tab_title, index, self.home.as_deref(), now);
                changed |= tab_changed;
                if let Some(due) = due {
                    next = Some(next.map_or(due, |next| next.min(due)));
                }
            }
        }
        (changed, next)
    }

    /// Makes the titles of the panes of the tab at `index` again. Returns whether any
    /// changed.
    fn update_tab_title(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs.get_mut(index) else {
            return false;
        };
        tab.update_titles(&self.settings.tab_title, index, self.home.as_deref())
    }

    /// Makes the titles of every tab again, when the format or the positions change.
    /// Returns whether any changed.
    fn update_tab_titles(&mut self) -> bool {
        let mut changed = false;
        for index in 0..self.tabs.len() {
            changed |= self.update_tab_title(index);
        }
        changed
    }

    /// Makes again the titles of the tabs whose output has settled, and gives when the
    /// next one is due.
    fn advance_titles(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let mut changed = false;
        let mut next: Option<Instant> = None;
        for index in 0..self.tabs.len() {
            let Some(tab) = self.tabs.get_mut(index) else {
                continue;
            };
            let (tab_changed, due) =
                tab.advance_titles(&self.settings.tab_title, index, self.home.as_deref(), now);
            changed |= tab_changed;
            if let Some(due) = due {
                next = Some(next.map_or(due, |next| next.min(due)));
            }
        }
        let (background, due) = self.advance_background_titles(now);
        changed |= background;
        if let Some(due) = due {
            next = Some(next.map_or(due, |next| next.min(due)));
        }
        if changed {
            self.refresh_tab_bar();
        }
        next
    }

    /// Starts a shell for a new tab, at the size of the grid: in the directory of the
    /// active tab when `inherit`, as `working-directory` says. `None` if it cannot start.
    fn spawn_session(&mut self, inherit: bool) -> Option<Session> {
        let cwd = self.start_directory(inherit);
        self.spawn_session_in(cwd)
    }

    /// Starts a shell in `cwd` (`None` is where Bamboo runs) for a new tab.
    fn spawn_session_in(&mut self, cwd: Option<PathBuf>) -> Option<Session> {
        let id = self.next_session;
        self.next_session += 1;
        let cell = self.renderer.cell_metrics();
        match Session::spawn(
            id,
            &self.settings,
            cwd,
            (cell.width, cell.height),
            self.grid,
            self.proxy.clone(),
        ) {
            Ok(session) => Some(session),
            Err(error) => {
                tracing::warn!(%error, "could not open a tab");
                None
            }
        }
    }

    /// Where a new shell starts: from the active tab when `inherit` (a new tab), or as
    /// when Bamboo opens (a new window of the sidebar).
    fn start_directory(&self, inherit: bool) -> Option<PathBuf> {
        let active = self.tabs.active().filter(|_| inherit);
        // The terminal is locked only to copy the directory.
        let osc = active.and_then(|session| session.terminal.lock().current_directory().cloned());
        let system = active.and_then(|session| session.pty.cwd());
        let tab = active.map(|_| Inherited {
            osc: osc.as_ref(),
            system: system.as_deref(),
        });
        directory::choose(
            &self.settings.working_directory,
            tab,
            &self.places.env(),
            &is_dir,
        )
    }

    /// Opens a tab with a new shell at the end and shows it. If the shell cannot start,
    /// the tabs stay as they were.
    fn new_tab(&mut self) {
        let Some(session) = self.spawn_session(true) else {
            return;
        };
        let previous = self.tabs.active_index();
        self.tabs.push(Tab::new(session));
        // A new tab can change the `{index}` of none of the others, but makes its own.
        self.update_tab_titles();
        self.show_active_tab(Some(previous));
    }

    /// Shows the tab at `index`, if it is not the one shown.
    fn activate_tab(&mut self, index: usize) {
        let previous = self.tabs.active_index();
        if index != previous && self.tabs.activate(index) {
            self.show_active_tab(Some(previous));
        }
    }

    /// Opens a window in the sidebar with a tab of its own, at the end, and shows it. If
    /// the shell cannot start, nothing changes.
    fn new_window(&mut self) {
        self.end_peek();
        let Some(session) = self.spawn_session(false) else {
            return;
        };
        self.leave_window();
        let last = (0..self.windows.len())
            .last()
            .and_then(|index| self.windows.get(index))
            .map(|slot| slot.icon);
        let id = self.next_window;
        self.next_window += 1;
        self.windows.push(WindowSlot::new(id, last));
        self.tabs = Tabs::new(Tab::new(session));
        self.enter_window();
    }

    /// Shows the window of the sidebar at `index`, with its tabs, if it is not the one
    /// shown.
    fn activate_window(&mut self, index: usize) {
        // Choosing a window, even the one shown, ends a peek.
        self.end_peek();
        if index == self.windows.active_index() || index >= self.windows.len() {
            return;
        }
        self.leave_window();
        self.windows.activate(index);
        self.tabs = self
            .windows
            .active_mut()
            .map(|slot| std::mem::take(&mut slot.tabs))
            .unwrap_or_default();
        self.enter_window();
    }

    /// Before another window is shown: the name being edited is kept, the tab shown is
    /// left, and the tabs go back to their window.
    fn leave_window(&mut self) {
        self.pane_drag = None;
        self.latency.discard();
        self.finish_rename();
        self.close_search();
        self.cancel_preedit();
        self.bar_drag = None;
        if let Some(session) = self.tabs.active_mut() {
            session.left_at = Some(Instant::now());
            if self.focused {
                report_focus(session, false);
            }
        }
        if let Some(slot) = self.windows.active_mut() {
            slot.tabs = std::mem::take(&mut self.tabs);
        }
    }

    /// After the tabs of a window are in `tabs`: they appear in their places, and its
    /// active tab is shown.
    fn enter_window(&mut self) {
        self.renderer.reset_tab_ids();
        self.bar_scroll = BarScroll::default();
        self.update_tab_titles();
        self.show_active_tab(None);
    }

    /// The window shown has no tabs left: it goes, and its neighbor is shown. Returns
    /// whether any window is left.
    fn remove_empty_window(&mut self) -> bool {
        drop(self.windows.remove(self.windows.active_index()));
        let Some(slot) = self.windows.active_mut() else {
            return false;
        };
        self.tabs = std::mem::take(&mut slot.tabs);
        self.enter_window();
        true
    }

    /// The shell of the session `id` ended: its tab closes, and its window with its last
    /// tab. Returns whether any tab is left.
    fn close_session(&mut self, id: SessionId) -> bool {
        if let Some(index) = self.tabs.position(|tab| tab.contains(id)) {
            // A pane among others closes alone (H13.1 R8).
            if self.tabs.get(index).is_some_and(|tab| tab.panes() > 1) {
                if index == self.tabs.active_index() {
                    self.remove_pane(id);
                } else if let Some(tab) = self.tabs.get_mut(index) {
                    drop(tab.remove(id));
                }
                return true;
            }
            // Its shell has exited, so dropping the session does not wait for it.
            return self.remove_tab(index);
        }
        // A tab of a window not shown.
        let found = (0..self.windows.len()).find_map(|window| {
            let index = self
                .windows
                .get(window)?
                .tabs
                .position(|tab| tab.contains(id))?;
            Some((window, index))
        });
        if let Some((window, index)) = found
            && let Some(slot) = self.windows.get_mut(window)
        {
            if let Some(tab) = slot.tabs.get_mut(index)
                && tab.panes() > 1
            {
                drop(tab.remove(id));
                return !self.tabs.is_empty();
            }
            drop(slot.tabs.remove(index));
            if slot.tabs.is_empty() {
                drop(self.windows.remove(window));
            }
            self.refresh_tab_bar();
        }
        // Otherwise a tab closed with `close_tab`: its shell ends after the tab is gone.
        !self.tabs.is_empty()
    }

    /// Closes the active tab, asking first when a program other than the shell runs in
    /// its foreground. Closing the last one leaves the window without tabs, and the
    /// application ends.
    fn close_tab(&mut self) {
        self.close_tab_at(self.tabs.active_index());
    }

    /// Closes the tab at `index`, asking first when a program other than the shell runs
    /// in its foreground.
    fn close_tab_at(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        // Every pane of it ends (H13.1 R7).
        let running = tab.running();
        let close = match running.as_slice() {
            [] => true,
            [one] => closing::should_close(Some(one.clone()), dialog::confirm_close_tab),
            _ => closing::should_close_all(&running, dialog::confirm_close_tab_detail),
        };
        if close {
            self.remove_tab(index);
        }
    }

    /// Takes out the tab at `index` and lets its session go: the shell gets `SIGHUP`, as
    /// when the window closes. The neighbor takes the place of the active tab. Returns
    /// whether any tab is left.
    fn remove_tab(&mut self, index: usize) -> bool {
        let was_active = index == self.tabs.active_index();
        let id = self.tabs.get(index).map(|session| session.id);
        if id.is_some() && self.renaming.as_ref().and_then(Renaming::tab) == id {
            // Its name was being edited: the edit goes with it.
            self.renaming = None;
        }
        drop(self.tabs.remove(index));
        if self.tabs.is_empty() {
            return self.remove_empty_window();
        }
        // The tabs after it moved one place to the left.
        self.update_tab_titles();
        if was_active {
            self.show_active_tab(None);
        } else {
            self.refresh_tab_bar();
        }
        true
    }

    /// Draws and types into the tab that just became active. `previous` is the index of
    /// the one shown before, if it is still open.
    ///
    /// A tab that was in the background takes the size of the grid now, once. With the
    /// focus in the window, the tab left and the tab shown learn it if they asked
    /// (`?1004`).
    fn show_active_tab(&mut self, previous: Option<usize>) {
        // A line being dragged belongs to the tab left; its panes take their size when
        // it shows again.
        self.pane_drag = None;
        self.cancel_sequence();
        // A key waiting for its echo belongs to the tab left.
        self.latency.discard();
        // The search belongs to the tab that was shown (H11.1 R2), and so does what was
        // being composed.
        self.close_search();
        self.cancel_preedit();
        if let Some(session) = previous.and_then(|index| self.tabs.get_mut(index)) {
            session.left_at = Some(Instant::now());
        }
        if self.focused
            && let Some(session) = previous.and_then(|index| self.tabs.get(index))
        {
            report_focus(session, false);
        }
        let Some(session) = self.tabs.active_mut() else {
            return;
        };
        session.activity = false;
        session.restored = false;
        // Its panes take their places and sizes, once, without gliding.
        self.pane_glide = None;
        self.layout_panes();
        let Some(session) = self.tabs.active() else {
            return;
        };
        self.terminal = Arc::clone(&session.terminal);
        self.sync.reset();
        if self.focused {
            report_focus(session, true);
        }
        self.pointer = Pointer::default();
        self.selector = Selector::default();
        self.renderer.invalidate();
        self.reveal_active_tab();
        self.refresh_tab_bar();
        self.restart_blink();
        self.window.request_redraw();
    }

    /// Gives the renderer the tabs as they are now, with the name being edited.
    fn refresh_tab_bar(&mut self) {
        // Every way a name stops being edited shows it in the bar again.
        self.release_rename_peek();
        self.limit_bar_scroll();
        self.renderer.set_tab_strip(self.strip_options());
        let shortcuts = self.tab_shortcuts();
        self.renderer.set_tab_shortcuts(&shortcuts);
        self.update_bar_hover();
        self.refresh_title();
        self.refresh_sidebar();
        let editing = self.renaming.as_ref().and_then(|renaming| {
            let id = renaming.tab()?;
            let index = self.tabs.position(|session| session.id == id)?;
            Some((index, compose(&renaming.edit, self.preedit.as_ref())))
        });
        let labels: Vec<&str> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, session)| match &editing {
                Some((editing, edit)) if *editing == index => edit.text.as_str(),
                _ => session.label(),
            })
            .collect();
        self.renderer.set_tab_bar(&labels, self.tabs.active_index());
        let ids: Vec<u64> = self.tabs.iter().map(|session| session.id).collect();
        self.renderer.set_tab_ids(&ids);
        let activity: Vec<bool> = self.tabs.iter().map(|session| session.activity).collect();
        self.renderer.set_tab_activity(&activity);
        self.renderer
            .set_tab_edit(editing.map(|(index, edit)| TabEdit {
                index,
                cursor: edit.cursor,
                selected: edit.selected,
                composing: edit.composing,
            }));
        self.window.request_redraw();
    }

    /// Gives the renderer the windows of the sidebar, with their name or the folder of
    /// their active tab, and the name being edited.
    fn refresh_sidebar(&mut self) {
        let active = self.windows.active_index();
        let editing = self.renaming.as_ref().and_then(|renaming| {
            let id = renaming.window()?;
            let index = self.windows.position(|slot| slot.id == id)?;
            Some((index, compose(&renaming.edit, self.preedit.as_ref())))
        });
        let entries: Vec<SidebarEntry> = (0..self.windows.len())
            .filter_map(|index| {
                let slot = self.windows.get(index)?;
                let label = match &editing {
                    Some((editing, edit)) if *editing == index => edit.text.clone(),
                    _ => self.window_label(index),
                };
                Some(SidebarEntry {
                    icon: slot.icon,
                    activity: activity::window_marked(
                        index == active,
                        slot.tabs.iter().map(|session| session.activity),
                    ),
                    label,
                })
            })
            .collect();
        let ids: Vec<u64> = self.windows.iter().map(|slot| slot.id).collect();
        self.renderer.set_sidebar_ids(&ids);
        self.renderer.set_sidebar_entries(&entries, active);
        self.renderer
            .set_sidebar_edit(editing.map(|(index, edit)| TabEdit {
                index,
                cursor: edit.cursor,
                selected: edit.selected,
                composing: edit.composing,
            }));
        let shown = (active, self.windows.len());
        if self.sidebar_revealed != Some(shown) {
            // A window was chosen, opened or closed, or Bamboo just started (at once).
            let first = self.sidebar_revealed.is_none();
            self.sidebar_revealed = Some(shown);
            self.limit_sidebar_scroll();
            self.reveal_active_window(first);
        }
        self.window.request_redraw();
    }

    /// What the entry of the window at `index` shows: its name, or the folder of its
    /// active tab.
    fn window_label(&self, index: usize) -> String {
        let Some(slot) = self.windows.get(index) else {
            return String::new();
        };
        if let Some(name) = &slot.name {
            return name.clone();
        }
        let tabs = if index == self.windows.active_index() {
            &self.tabs
        } else {
            &slot.tabs
        };
        tabs.active()
            .map(|session| session.folder.clone())
            .unwrap_or_default()
    }

    /// Whether the pointer is over the sidebar.
    fn on_sidebar(&self) -> bool {
        self.position.0 >= 0.0 && self.position.0 < f64::from(self.renderer.sidebar_drawn_width())
    }

    /// Whether the pointer is over the tab bar, right of the sidebar.
    fn on_tab_bar(&self) -> bool {
        !self.on_sidebar()
            && self.position.1 >= 0.0
            && self.position.1 < f64::from(self.renderer.tab_bar_height())
    }

    /// What of the sidebar is under the pointer.
    fn sidebar_hit(&self) -> Option<SidebarHit> {
        if !self.on_sidebar() {
            return None;
        }
        self.renderer
            .sidebar_layout(self.windows.len())
            .hit(self.position.0 as f32, self.position.1 as f32)
    }

    /// Shows the border of what of the sidebar is under the pointer.
    fn update_sidebar_hover(&mut self) {
        let hover = self.pointer_inside.then(|| self.sidebar_hit()).flatten();
        if hover != self.sidebar_hover {
            self.sidebar_hover = hover;
            self.renderer.set_sidebar_hover(hover);
            self.window.request_redraw();
        }
    }

    /// The left button went down on the sidebar: a window is shown, or the `+` opens one.
    /// Anywhere else it moves the window, as the title bar did.
    /// A press on an entry can drag it, and a second one soon after edits its name.
    fn sidebar_click(&mut self) {
        let now = Instant::now();
        let last = self.last_sidebar_click.take();
        if self.on_sidebar_toggle() {
            self.toggle_sidebar();
            return;
        }
        match self.sidebar_hit() {
            Some(SidebarHit::Entry(index)) => {
                self.activate_window(index);
                let double = last.is_some_and(|(at, entry)| {
                    entry == index && now.duration_since(at) <= MULTI_CLICK
                });
                if double {
                    self.start_window_rename(index);
                } else {
                    self.last_sidebar_click = Some((now, index));
                    self.entry_drag = Some(index);
                }
            }
            Some(SidebarHit::NewWindow) => self.new_window(),
            Some(SidebarHit::ScrollUp) => self.scroll_windows(-1.0),
            Some(SidebarHit::ScrollDown) => self.scroll_windows(1.0),
            None => self.drag_window(),
        }
    }

    /// The right button went down on the sidebar: the menu of the system offers what can
    /// be done with the entry under the pointer, or a new window anywhere else.
    fn sidebar_menu(&mut self) {
        let entry = match self.sidebar_hit() {
            Some(SidebarHit::Entry(index)) => Some(index),
            _ => None,
        };
        let scale = self.window.scale_factor();
        let point = (self.position.0 / scale, self.position.1 / scale);
        let choice = menu::context_menu(&self.window, point, &menu::menu_items(entry.is_some()));
        // The menu takes the release of the button: nothing is left pressed.
        self.bar_press = false;
        match (choice, entry) {
            (Some(MenuChoice::Rename), Some(index)) => self.start_window_rename(index),
            (Some(MenuChoice::Close), Some(index)) => self.close_window(index),
            (Some(MenuChoice::NewSpace), _) => self.new_window(),
            _ => {}
        }
    }

    /// The pointer moved with an entry of the sidebar held: over another entry, the held
    /// one takes its place.
    fn drag_entry(&mut self) {
        let Some(from) = self.entry_drag else {
            return;
        };
        if let Some(SidebarHit::Entry(to)) = self.sidebar_hit()
            && to != from
            && self.windows.move_tab(from, to)
        {
            self.entry_drag = Some(to);
            self.last_sidebar_click = None;
            self.refresh_sidebar();
        }
    }

    /// Closes the window of the sidebar at `index` with all its tabs, asking first when
    /// a program other than the shell runs in the foreground of any of them. The window
    /// shown gives its place to its neighbor; closing the last one ends the application.
    fn close_window(&mut self, index: usize) {
        let active = self.windows.active_index();
        let Some(slot) = self.windows.get(index) else {
            return;
        };
        let tabs = if index == active {
            &self.tabs
        } else {
            &slot.tabs
        };
        let running: Vec<_> = tabs.iter().flat_map(Tab::running).collect();
        if !closing::should_close_all(&running, dialog::confirm_close_space) {
            return;
        }
        let id = slot.id;
        self.last_sidebar_click = None;
        self.entry_drag = None;
        if self.renaming.as_ref().and_then(Renaming::window) == Some(id) {
            self.renaming = None;
        }
        if index == active {
            // A tab of it may be being renamed: the edit goes with it. Dropping the
            // sessions sends their shells `SIGHUP`.
            if self.renaming.as_ref().and_then(Renaming::tab).is_some() {
                self.renaming = None;
            }
            self.bar_drag = None;
            drop(std::mem::take(&mut self.tabs));
            self.remove_empty_window();
        } else {
            drop(self.windows.remove(index));
            self.refresh_tab_bar();
        }
    }

    /// Moves the window with the pointer while the button is held: the content covers
    /// the title bar, so the empty places at the top do what it did.
    fn drag_window(&mut self) {
        self.set_movable(true);
        if let Err(error) = self.window.drag_window() {
            tracing::debug!(%error, "could not move the window");
        }
    }

    /// Whether the system moves the window when the pointer drags the place of the title
    /// bar. It is off but while `drag_window` moves it: the tab bar stands there, and the
    /// system decides before the press reaches the application, so a tab dragged would
    /// move the window instead.
    fn set_movable(&mut self, movable: bool) {
        if self.movable != movable {
            self.movable = movable;
            appearance::set_movable(&self.window, movable);
        }
    }

    /// The left button went down on the tab bar: a tab becomes active and can be dragged,
    /// a second press on it soon after edits its name, and the `+` opens a tab.
    fn tab_bar_click(&mut self) {
        let now = Instant::now();
        match self.bar_hit() {
            Some(Hit::Tab(index)) => {
                self.activate_tab(index);
                let double = self
                    .last_bar_click
                    .is_some_and(|(at, tab)| tab == index && now.duration_since(at) <= MULTI_CLICK);
                if double {
                    self.last_bar_click = None;
                    self.start_rename(index);
                } else {
                    self.last_bar_click = Some((now, index));
                    self.bar_drag = Some(index);
                }
            }
            Some(Hit::Close(index)) => {
                self.last_bar_click = None;
                self.close_tab_at(index);
            }
            Some(Hit::NewTab) => {
                self.last_bar_click = None;
                self.new_tab();
            }
            Some(Hit::ScrollLeft) => {
                self.last_bar_click = None;
                self.scroll_tabs(-1.0);
            }
            Some(Hit::ScrollRight) => {
                self.last_bar_click = None;
                self.scroll_tabs(1.0);
            }
            None => {
                self.last_bar_click = None;
                self.drag_window();
            }
        }
    }

    /// Whether the pointer is on the button that folds the sidebar.
    fn on_sidebar_toggle(&self) -> bool {
        let (x, y) = (self.position.0 as f32, self.position.1 as f32);
        self.renderer
            .sidebar_toggle_rect()
            .is_some_and(|[left, top, width, height]| {
                left <= x && x < left + width && top <= y && y < top + height
            })
    }

    /// What of the bar is under the pointer. The `×` of the tab whose name is being
    /// edited does not show, so there it is the tab.
    fn bar_hit(&self) -> Option<Hit> {
        let x = self.position.0 as f32 - self.renderer.tab_bar_left() as f32;
        let hit = self.bar_strip().hit(x)?;
        let editing = self
            .renaming
            .as_ref()
            .and_then(Renaming::tab)
            .and_then(|id| self.tabs.position(|session| session.id == id));
        Some(match hit {
            Hit::Close(index) if editing == Some(index) => Hit::Tab(index),
            hit => hit,
        })
    }

    /// How the tabs are placed now: the same layout the renderer draws.
    fn bar_strip(&self) -> TabStrip {
        self.bar_strip_at(self.bar_scroll.value(Instant::now()))
    }

    /// How the tabs are placed with the row scrolled `scroll` pixels.
    fn bar_strip_at(&self, scroll: f32) -> TabStrip {
        let size = self.window.inner_size();
        TabStrip::layout(
            self.tabs.len(),
            self.tabs.active_index(),
            StripBar {
                width: size.width.saturating_sub(self.renderer.tab_bar_left()) as f32,
                height: self.renderer.tab_bar_height() as f32,
                cell: self.renderer.bar_cell_metrics().width.max(1) as f32,
                scale: self.window.scale_factor() as f32,
            },
            StripOptions {
                min_width: self.settings.tab_min_width,
                scroll,
            },
        )
    }

    fn strip_options(&self) -> StripOptions {
        StripOptions {
            min_width: self.settings.tab_min_width,
            scroll: self.bar_scroll.value(Instant::now()),
        }
    }

    /// The shortcut each tab shows: the one of `goto_tab` with its number.
    fn tab_shortcuts(&self) -> Vec<Option<String>> {
        (1..=self.tabs.len())
            .map(|position| {
                let position = u16::try_from(position).ok()?;
                self.settings
                    .keybinds
                    .trigger_for(&Action::GotoTab(position))
                    .map(|trigger| trigger.symbols())
            })
            .collect()
    }

    /// Keeps the scroll, and where it is going, within what the row of tabs has to
    /// scroll after the tabs or the window changed.
    fn limit_bar_scroll(&mut self) {
        let now = Instant::now();
        let max = self.bar_strip_at(0.0).max_scroll;
        let current = self.bar_scroll.value(now);
        let target = self.bar_scroll.target();
        if self.bar_scroll.moving(now) {
            if target > max {
                self.bar_scroll.animate_to(max, now);
            }
        } else if current > max {
            self.bar_scroll.jump(max);
        }
    }

    /// Scrolls the bar, gliding, so that the active tab is in its place, as little as it
    /// takes.
    fn reveal_active_tab(&mut self) {
        let target = self.bar_scroll.target();
        let wanted = self
            .bar_strip_at(target)
            .scroll_showing(self.tabs.active_index());
        self.glide_bar_to(wanted);
    }

    /// Glides the bar to `scroll`, kept within what it can scroll.
    fn glide_bar_to(&mut self, scroll: f32) {
        let max = self.bar_strip_at(0.0).max_scroll;
        let scroll = scroll.clamp(0.0, max);
        if scroll != self.bar_scroll.target() {
            self.bar_scroll.animate_to(scroll, Instant::now());
            self.window.request_redraw();
        }
    }

    /// Scrolls the bar `steps` tabs, to the right when positive, gliding. It does not
    /// change the active tab.
    fn scroll_tabs(&mut self, steps: f32) {
        let strip = self.bar_strip();
        self.glide_bar_to(self.bar_scroll.target() + steps * strip.width);
    }

    /// Moves the scroll of the bar one frame along its glide, and asks for the next
    /// frame while a tab opens, closes or moves. Returns when the next frame is due, or
    /// `None` when nothing in the bar moves.
    pub fn advance_bar_scroll(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let before = self.bar_scroll;
        let moving = self.bar_scroll.moving(now);
        if moving || before != self.bar_scroll {
            self.renderer.set_tab_strip(self.strip_options());
            self.update_bar_hover();
            self.window.request_redraw();
        }
        let tabs_moving = self.renderer.tab_bar_animating();
        if tabs_moving {
            self.window.request_redraw();
        }
        (moving || tabs_moving).then(|| now + BAR_SCROLL_FRAME)
    }

    /// How the entries of the sidebar are placed now: the layout the renderer draws.
    fn sidebar_layout(&self) -> bamboo_ui::Sidebar {
        self.renderer.sidebar_layout(self.windows.len())
    }

    /// Gives the renderer the scroll of the sidebar at `now`.
    fn push_sidebar_scroll(&mut self, now: Instant) {
        self.renderer
            .set_sidebar_scroll(self.sidebar_scroll.value(now));
        self.update_sidebar_hover();
        self.window.request_redraw();
    }

    /// Keeps the scroll of the sidebar, and where it is going, within what the column
    /// has to scroll after the windows or the window changed.
    fn limit_sidebar_scroll(&mut self) {
        let now = Instant::now();
        let max = self.sidebar_layout().max_scroll;
        if self.sidebar_scroll.moving(now) {
            if self.sidebar_scroll.target() > max {
                self.sidebar_scroll.animate_to(max, now);
            }
        } else if self.sidebar_scroll.value(now) > max {
            self.sidebar_scroll.jump(max);
            self.push_sidebar_scroll(now);
        }
    }

    /// Scrolls the sidebar so that the active window is in its place, as little as it
    /// takes: gliding, or at once when Bamboo starts.
    fn reveal_active_window(&mut self, at_once: bool) {
        let wanted = self
            .sidebar_layout()
            .scroll_showing_from(self.sidebar_scroll.target(), self.windows.active_index());
        if at_once {
            self.sidebar_scroll.jump(wanted);
            self.push_sidebar_scroll(Instant::now());
        } else {
            self.glide_sidebar_to(wanted);
        }
    }

    /// Glides the sidebar to `scroll`, kept within what it can scroll.
    fn glide_sidebar_to(&mut self, scroll: f32) {
        let scroll = scroll.clamp(0.0, self.sidebar_layout().max_scroll);
        if scroll != self.sidebar_scroll.target() {
            self.sidebar_scroll.animate_to(scroll, Instant::now());
            self.window.request_redraw();
        }
    }

    /// Scrolls the sidebar `steps` entries, down when positive, gliding. It does not
    /// change the active window.
    fn scroll_windows(&mut self, steps: f32) {
        let step = self.sidebar_layout().step();
        self.glide_sidebar_to(self.sidebar_scroll.target() + steps * step);
    }

    /// Moves the scroll of the sidebar one frame along its glide. Returns when the next
    /// frame is due, or `None` when it does not move.
    fn advance_sidebar_scroll(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let before = self.sidebar_scroll;
        let moving = self.sidebar_scroll.moving(now);
        if moving || before != self.sidebar_scroll {
            self.push_sidebar_scroll(now);
        }
        moving.then(|| now + BAR_SCROLL_FRAME)
    }

    /// The wheel or the trackpad over the sidebar: a notch of the wheel glides one entry,
    /// and the trackpad moves the column as far as the vertical gesture.
    fn sidebar_wheel(&mut self, delta: MouseScrollDelta) {
        let layout = self.sidebar_layout();
        if layout.max_scroll <= 0.0 {
            return;
        }
        match delta {
            MouseScrollDelta::LineDelta(_, lines) => {
                if lines != 0.0 {
                    let steps = lines.abs().round().max(1.0);
                    self.scroll_windows(if lines > 0.0 { -steps } else { steps });
                }
            }
            MouseScrollDelta::PixelDelta(position) => {
                let scroll = (layout.scroll - position.y as f32).clamp(0.0, layout.max_scroll);
                self.sidebar_scroll.jump(scroll);
                self.push_sidebar_scroll(Instant::now());
            }
        }
    }

    /// The wheel or the trackpad over the bar: a notch of the wheel glides one tab, and
    /// the trackpad moves the row as far as the gesture. What scrolls the history up moves
    /// the bar to the left.
    fn bar_wheel(&mut self, delta: MouseScrollDelta) {
        let strip = self.bar_strip();
        if strip.max_scroll <= 0.0 {
            return;
        }
        let dominant = |x: f64, y: f64| if x.abs() > y.abs() { x } else { y };
        match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                let lines = dominant(f64::from(x), f64::from(y));
                if lines != 0.0 {
                    let steps = lines.abs().round().max(1.0) as f32;
                    self.scroll_tabs(if lines > 0.0 { -steps } else { steps });
                }
            }
            MouseScrollDelta::PixelDelta(position) => {
                let moved = dominant(position.x, position.y) as f32;
                let scroll = (strip.scroll - moved).clamp(0.0, strip.max_scroll);
                self.bar_scroll.jump(scroll);
                self.renderer.set_tab_strip(self.strip_options());
                self.update_bar_hover();
                self.window.request_redraw();
            }
        }
    }

    /// Shows the `×` of the tab under the pointer, if it is over the bar.
    fn update_bar_hover(&mut self) {
        self.update_sidebar_hover();
        self.update_edge_cursor();
        let on_bar = self.pointer_inside && self.on_tab_bar();
        let hover = match on_bar.then(|| self.bar_hit()).flatten() {
            Some(Hit::Tab(index)) => Some(TabHover {
                index,
                close: false,
            }),
            Some(Hit::Close(index)) => Some(TabHover { index, close: true }),
            _ => None,
        };
        let new_tab = on_bar && matches!(self.bar_hit(), Some(Hit::NewTab));
        if new_tab != self.new_tab_hover {
            self.new_tab_hover = new_tab;
            self.renderer.set_new_tab_hover(new_tab);
            self.window.request_redraw();
        }
        if hover != self.bar_hover {
            self.bar_hover = hover;
            self.renderer.set_tab_hover(hover);
            self.window.request_redraw();
        }
    }

    /// The pointer left the window: no tab is under it.
    fn cursor_left(&mut self) {
        self.pointer_inside = false;
        self.update_bar_hover();
        self.update_link();
    }

    /// The pointer moved with a tab held: over another tab, the held one takes its place.
    fn drag_tab(&mut self) {
        let Some(from) = self.bar_drag else {
            return;
        };
        if let Some(Hit::Tab(to) | Hit::Close(to)) = self.bar_hit()
            && to != from
            && self.tabs.move_tab(from, to)
        {
            self.bar_drag = Some(to);
            // The `{index}` of the tabs in between changed.
            self.update_tab_titles();
            self.refresh_tab_bar();
        }
    }

    /// Opens the name of the tab at `index` for editing in the bar, unless one is being
    /// edited already.
    fn start_rename(&mut self, index: usize) {
        if self.renaming.is_some() {
            return;
        }
        let Some(renaming) = self.tabs.get(index).map(|session| Renaming {
            target: RenameTarget::Tab(session.id),
            edit: LineEdit::new(session.label()),
        }) else {
            return;
        };
        self.cancel_sequence();
        self.renaming = Some(renaming);
        self.refresh_tab_bar();
    }

    /// How many cells of text an entry of the sidebar has room for when drawn `width`
    /// points wide.
    fn label_cells_at(&mut self, width: f32) -> usize {
        let drawn = self.renderer.sidebar_drawn_width() as f32 / self.window.scale_factor() as f32;
        let overlay = self.peek_width.map(|_| drawn);
        self.renderer.set_sidebar_overlay(Some(width));
        let cells = self.renderer.sidebar_label_cells();
        self.renderer.set_sidebar_overlay(overlay);
        cells
    }

    /// Opens the name of the window of the sidebar at `index` for editing in its entry,
    /// unless a name is being edited already. A sidebar too narrow for the text unfolds
    /// first; a hidden or peeking one peeks until the edit ends.
    fn start_window_rename(&mut self, index: usize) {
        if self.renaming.is_some() {
            return;
        }
        let Some(id) = self.windows.get(index).map(|slot| slot.id) else {
            return;
        };
        // The name is edited in the peeking sidebar, which stays open until the edit
        // ends, wide enough for the text (H9.8 R10).
        let mut peek = None;
        if self.peek_width.is_some() || self.dock.hidden() {
            let mut width = self.sidebar.expanded();
            if self.label_cells_at(width) < MIN_LABEL_CELLS {
                width = self.sidebar.max();
            }
            peek = Some(width);
        } else if self.renderer.sidebar_label_cells() < MIN_LABEL_CELLS {
            let now = Instant::now();
            if self.sidebar.folded() {
                self.sidebar.toggle(now, self.settings.sidebar_animation);
            } else {
                let max = self.sidebar.max();
                self.sidebar
                    .animate_to(max, now, self.settings.sidebar_animation);
            }
            self.step_sidebar(now);
        }
        let edit = LineEdit::new(&self.window_label(index));
        self.cancel_sequence();
        self.renaming = Some(Renaming {
            target: RenameTarget::Window(id),
            edit,
        });
        if let Some(width) = peek {
            // Set once the edit exists, which is what holds the sidebar open.
            self.rename_peek = true;
            if !self.peek_width.is_some_and(|peek| peek.target() >= width) {
                self.open_peek(width);
            }
        }
        self.refresh_tab_bar();
    }

    /// Keeps the name being edited: a text with more than blanks names the tab or the
    /// window, and an empty one gives it back its title or its folder.
    fn commit_rename(&mut self, text: &str) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        let name = Some(text.trim())
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
        match renaming.target {
            RenameTarget::Tab(id) => {
                if let Some(index) = self.tabs.position(|session| session.id == id)
                    && let Some(session) = self.tabs.get_mut(index)
                {
                    session.name = name;
                }
            }
            RenameTarget::Window(id) => {
                if let Some(index) = self.windows.position(|slot| slot.id == id)
                    && let Some(slot) = self.windows.get_mut(index)
                {
                    slot.name = name;
                }
            }
        }
        self.refresh_tab_bar();
    }

    /// Keeps the name being edited, if any: a click elsewhere ends the edit.
    fn finish_rename(&mut self) {
        if let Some(text) = self
            .renaming
            .as_ref()
            .map(|renaming| renaming.edit.text().to_owned())
        {
            self.commit_rename(&text);
        }
    }

    /// A key while a name is being edited: it goes to the field.
    fn rename_key(&mut self, event: &KeyEvent) {
        let input = rename_input(event, self.modifiers);
        let pasted;
        let key = match input {
            Some(RenameInput::Key(key)) => key,
            Some(RenameInput::Paste) => {
                pasted = clipboard::Clipboard::get(&mut self.clipboard).unwrap_or_default();
                EditKey::Text(&pasted)
            }
            None => return,
        };
        self.edit_name(key);
    }

    /// Gives `key` to the field of the name being edited.
    fn edit_name(&mut self, key: EditKey<'_>) {
        let Some(renaming) = self.renaming.as_mut() else {
            return;
        };
        match renaming.edit.key(key) {
            EditOutcome::Editing => self.refresh_tab_bar(),
            EditOutcome::Commit(text) => self.commit_rename(&text),
            EditOutcome::Cancel => {
                self.renaming = None;
                self.refresh_tab_bar();
            }
        }
    }

    /// Shows what the input method is composing in the field being edited, or at the
    /// cursor of the terminal; `None` takes it away.
    fn set_preedit(&mut self, preedit: Option<Preedit>) {
        if self.preedit == preedit {
            return;
        }
        self.preedit = preedit;
        let in_field = self.renaming.is_some() || self.search.is_some();
        self.renderer
            .set_preedit(self.preedit.clone().filter(|_| !in_field));
        if self.renaming.is_some() {
            self.refresh_tab_bar();
        } else if self.search.is_some() {
            self.refresh_search();
        }
        self.window.request_redraw();
    }

    /// Drops what the input method is composing, there and here: the tab or the window
    /// it was for is no longer the one shown, or Bamboo lost the focus.
    fn cancel_preedit(&mut self) {
        if self.preedit.is_some() {
            appearance::discard_marked_text(&self.window);
            // Off and on again, winit forgets it too.
            self.window.set_ime_allowed(false);
            self.window.set_ime_allowed(true);
            self.set_preedit(None);
        }
    }

    /// `cmd` held during a composition cancels it, and the input method stays off until
    /// `cmd` is released: otherwise the system would take the key of the shortcut to end
    /// the composition, and the shortcut would not happen (H11.5 R3).
    fn ime_modifiers(&mut self) {
        if self.modifiers.super_key() {
            if self.preedit.is_some() {
                appearance::discard_marked_text(&self.window);
                self.window.set_ime_allowed(false);
                self.ime_paused = true;
                self.set_preedit(None);
            }
        } else if self.ime_paused {
            self.ime_paused = false;
            self.window.set_ime_allowed(true);
        }
    }

    /// Text the input method committed: to the field being edited, or to the shell.
    fn commit_text(&mut self, text: &str) {
        if self.renaming.is_some() {
            self.edit_name(EditKey::Text(text));
        } else if self.search.is_some() {
            self.edit_search(EditKey::Text(text));
        } else {
            self.write_to_shell(text.as_bytes());
            self.key_typed();
        }
    }

    /// A key was typed into the shell: its echo is waited for, to measure it (H12.1).
    fn key_typed(&mut self) {
        self.latency.key_sent(Instant::now());
    }

    /// While a selection is dragged above or below the text, moves the view and the end
    /// of the selection at each step, faster the farther the pointer is, also with the
    /// pointer still. Gives when the next step is.
    fn advance_autoscroll(&mut self) -> Option<Instant> {
        let due = self.autoscroll_at?;
        let now = Instant::now();
        if !self.selector.dragging() {
            self.autoscroll_at = None;
            return None;
        }
        if now < due {
            return Some(due);
        }
        let metrics = self.renderer.cell_metrics();
        let origin = self.renderer.grid_origin();
        let (cell, edge) = pointer::drag_target(
            self.position,
            (metrics.width, metrics.height),
            origin,
            self.grid,
        );
        let rows = pointer::autoscroll_rows(self.position.1, metrics.height, origin.1, self.grid.0);
        let changed = {
            let mut terminal = lock(&self.terminal);
            edge != pointer::Edge::Inside
                && !terminal.alternate_screen()
                && pointer::drag_selection(&mut terminal, cell, edge, rows)
        };
        if !changed {
            // Over the text, at an end of the history, or with nothing to scroll: the
            // next move outside starts it again.
            self.autoscroll_at = None;
            return None;
        }
        self.window.request_redraw();
        self.autoscroll_at = Some(now + pointer::AUTOSCROLL_INTERVAL);
        self.autoscroll_at
    }

    /// Draws the frame that waited for its refresh, when it is due. Gives when that is.
    fn advance_frame(&mut self) -> Option<Instant> {
        if self.pacer.take_due(Instant::now()) {
            self.window.request_redraw();
        }
        self.pacer.deadline()
    }

    /// Paces the frames to the refresh of the screen the window is on.
    fn update_refresh(&mut self) {
        let rate = self
            .window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz());
        self.pacer.set_interval(pacing::interval(rate));
    }

    /// Finds the link under the pointer while `cmd` is held, and underlines it with the
    /// pointer as a hand; without `cmd`, or off the terminal, there is none.
    fn update_link(&mut self) {
        let link = (self.modifiers.super_key()
            && self.pointer_inside
            && !self.on_sidebar()
            && !self.on_tab_bar())
        .then(|| self.cell_under_pointer())
        .flatten()
        .and_then(|(row, col)| lock(&self.terminal).link_at(row, col));
        if link == self.link {
            return;
        }
        self.renderer
            .set_link_hover(link.as_ref().map_or(&[][..], |link| &link.cells));
        self.link = link;
        self.refresh_pointer_icon();
        self.window.request_redraw();
    }

    /// Opens the link under the pointer, or shows its file in Finder.
    fn open_link(&mut self) {
        let Some(link) = &self.link else {
            return;
        };
        match links::target(&link.uri, &self.places.hostname) {
            // Finder says nothing about a file that is not there: Bamboo does.
            Some(links::Target::Reveal(path)) if !path.exists() => {
                if let Some(duration) = self.settings.notice_duration {
                    self.notices
                        .flash("File not found", Instant::now(), duration);
                    self.refresh_notice();
                }
            }
            Some(target) => links::open(&target),
            None => {
                let scheme = link.uri.split(':').next().unwrap_or_default();
                tracing::info!(scheme, "link not opened: its scheme is not allowed");
            }
        }
    }

    /// Tells the input method where the cursor of the terminal is, so its window of
    /// candidates opens under it.
    fn place_ime(&mut self, cursor: (usize, usize)) {
        if self.ime_cell == Some(cursor) {
            return;
        }
        self.ime_cell = Some(cursor);
        let cell = self.renderer.cell_metrics();
        let origin = self.renderer.grid_origin();
        let x = origin.0 + cursor.1 as u32 * cell.width;
        let y = origin.1 + cursor.0 as u32 * cell.height;
        self.window.set_ime_cursor_area(
            PhysicalPosition::new(x, y),
            PhysicalSize::new(cell.width, cell.height),
        );
    }

    /// Opens the search of the active tab with the text it last looked for, selected,
    /// and looks for it again. With the field open, selects its text.
    fn open_search(&mut self) {
        if let Some(field) = self.search.as_mut() {
            field.edit.key(EditKey::SelectAll);
            self.refresh_search();
            return;
        }
        let Some(session) = self.tabs.active() else {
            return;
        };
        let field = SearchField {
            session: session.id,
            edit: LineEdit::new(&session.search_text),
        };
        let text = session.search_text.clone();
        self.cancel_sequence();
        self.search = Some(field);
        lock(&self.terminal).search(&text);
        self.refresh_search();
    }

    /// Ends the search, if one is open: the highlights go and the current match is
    /// selected.
    fn close_search(&mut self) {
        if self.search.take().is_some() {
            lock(&self.terminal).search_end(true);
            self.refresh_search();
        }
    }

    /// Gives the renderer the box of the search as it is now.
    fn refresh_search(&mut self) {
        let search = self.search.as_ref().map(|field| {
            let count = (!field.edit.text().is_empty())
                .then(|| lock(&self.terminal).search_count())
                .flatten();
            let shown = compose(&field.edit, self.preedit.as_ref());
            SearchBox {
                text: shown.text,
                cursor: shown.cursor,
                selected: shown.selected,
                count,
                composing: shown.composing,
            }
        });
        self.renderer.set_search_box(search);
        self.window.request_redraw();
    }

    /// A key while the search is open: it goes to the field, but for the shortcut of
    /// `search`, which selects the text.
    fn search_key(&mut self, event: &KeyEvent) {
        let alternate = lock(&self.terminal).alternate_screen();
        let is_search = trigger_of(event, self.key_modifiers())
            .and_then(|trigger| self.settings.keybinds.get(&trigger, alternate))
            == Some(&Action::Search);
        if is_search {
            self.open_search();
            return;
        }
        let pasted;
        let key = match search_input(event, self.modifiers) {
            Some(SearchInput::Key(key)) => key,
            Some(SearchInput::Paste) => {
                pasted = clipboard::Clipboard::get(&mut self.clipboard).unwrap_or_default();
                EditKey::Text(&pasted)
            }
            Some(SearchInput::Step { older }) => {
                lock(&self.terminal).search_step(older);
                self.refresh_search();
                return;
            }
            Some(SearchInput::Close) => {
                self.close_search();
                return;
            }
            None => return,
        };
        self.edit_search(key);
    }

    /// Gives `key` to the field of the search; a new text is looked for at once.
    fn edit_search(&mut self, key: EditKey<'_>) {
        let Some(field) = self.search.as_mut() else {
            return;
        };
        let before = field.edit.text().to_owned();
        if field.edit.key(key) != EditOutcome::Editing {
            return;
        }
        let text = field.edit.text().to_owned();
        let id = field.session;
        if text != before {
            if let Some(index) = self.tabs.position(|session| session.id == id)
                && let Some(session) = self.tabs.get_mut(index)
            {
                session.search_text.clone_from(&text);
            }
            lock(&self.terminal).search(&text);
        }
        self.refresh_search();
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

    fn handle_key(&mut self, event: &KeyEvent) {
        if self.renaming.is_some() {
            self.rename_key(event);
            return;
        }
        if self.search.is_some() {
            self.search_key(event);
            return;
        }
        let mods = self.key_modifiers();
        // The combination comes from the event, not from `translate_key`: with the
        // platform key held the event has no text, and the shortcuts must still work.
        let trigger = trigger_of(event, mods);
        self.pressed_key = trigger.map(|trigger| (event.physical_key, trigger.mods));
        let (input_modes, alternate, rows) = {
            let terminal = lock(&self.terminal);
            (
                terminal.input_modes(),
                terminal.alternate_screen(),
                terminal.rows(),
            )
        };
        let modes = pointer::key_modes(input_modes);
        // With the kitty protocol, `ctrl` and Meta send the code of the key without
        // modifiers (H3.5).
        let base = base_key(event);
        let key = translate_key(event, mods, base.as_deref(), modes);
        if trigger.is_none() && key.is_none() {
            // A modifier on its own, or a key that means nothing: it does not touch a
            // sequence that waits.
            return;
        }
        // With something selected, `shift` and an arrow grow the selection instead of
        // going to the program.
        if let Some(key) = key
            && let Some(action) = bamboo_input::extend_key(key, mods)
        {
            let mut terminal = lock(&self.terminal);
            if terminal.has_selection() {
                if terminal.select_extend(extend_move(action)) {
                    self.window.request_redraw();
                }
                return;
            }
        }
        let bytes_of = |key: Option<Key<'_>>| {
            key.and_then(|key| bamboo_input::encode(key, mods, modes))
                .map(std::borrow::Cow::into_owned)
        };
        // The keybindings come before the encoding of the key.
        let Some(trigger) = trigger else {
            // A key that has no shortcut (the numeric keypad) ends a sequence that waits.
            self.give_back_sequence();
            self.type_key(key, mods, modes);
            return;
        };
        loop {
            let outcome = self.sequencer.press(
                &self.settings.keybinds,
                trigger,
                || bytes_of(key),
                alternate,
                Instant::now(),
                self.settings.sequence_timeout,
            );
            match outcome {
                Outcome::Action(action) => {
                    let action = action.clone();
                    self.refresh_notice();
                    self.apply_action(&action, rows);
                    return;
                }
                Outcome::Pending => {
                    self.refresh_notice();
                    return;
                }
                Outcome::Cancelled { replay, consumed } => {
                    self.write_replay(&replay);
                    self.refresh_notice();
                    if consumed {
                        return;
                    }
                    // The key that broke the sequence is handled again, as a new one.
                }
                Outcome::Unbound => break,
            }
        }
        self.type_key(key, mods, modes);
    }

    /// Sends a key to the shell as the bytes it encodes to, if any.
    fn type_key(&mut self, key: Option<Key<'_>>, mods: Modifiers, modes: bamboo_input::KeyModes) {
        let Some(key) = key else {
            return;
        };
        if let Some(bytes) = bamboo_input::encode(key, mods, modes) {
            self.show_what_is_typed();
            self.write_to_shell(&bytes);
            self.key_typed();
        }
    }

    /// Writes to the shell the keys of a sequence that did not complete, as if they had
    /// just been typed.
    fn write_replay(&mut self, bytes: &[u8]) {
        if !bytes.is_empty() {
            self.show_what_is_typed();
            self.write_to_shell(bytes);
        }
    }

    /// Ends the sequence that waits and sends its keys to the shell.
    fn give_back_sequence(&mut self) {
        if self.sequencer.is_pending() {
            let bytes = self.sequencer.flush();
            self.write_replay(&bytes);
            self.refresh_notice();
        }
    }

    /// Ends the sequence that waits without sending anything: the window lost the focus or
    /// the table of shortcuts changed.
    fn cancel_sequence(&mut self) {
        if self.sequencer.is_pending() {
            self.sequencer.cancel();
            self.refresh_notice();
        }
    }

    /// Ends the sequence that waits when its time is up, sending its keys to the shell.
    /// Gives when it runs out next, if there is one.
    fn advance_sequence(&mut self) -> Option<Instant> {
        if let Some(bytes) = self.sequencer.expire(Instant::now()) {
            self.write_replay(&bytes);
            self.refresh_notice();
        }
        self.sequencer.deadline()
    }

    /// Does what a keybinding asks for. `rows` is the height of the screen, for a page.
    fn apply_action(&mut self, action: &Action, rows: usize) {
        if let Some(scroll) = pointer::scroll_of(action, rows) {
            if pointer::apply_scroll(scroll, &mut lock(&self.terminal)) {
                self.window.request_redraw();
            }
            return;
        }
        match action {
            Action::Copy => {
                let copied = clipboard::copy_selection(&lock(&self.terminal), &mut self.clipboard);
                if copied && let Some(duration) = self.settings.notice_duration {
                    self.notices.flash("Copied", Instant::now(), duration);
                    self.refresh_notice();
                }
            }
            Action::Paste => self.paste_clipboard(),
            Action::Split => self.split_pane(None),
            Action::SplitRight => self.split_pane(Some(Direction::Right)),
            Action::SplitDown => self.split_pane(Some(Direction::Down)),
            Action::ClosePane => self.close_pane(),
            Action::FocusPane(side) => self.focus_pane_on(*side),
            Action::SendText(bytes) => {
                self.show_what_is_typed();
                self.write_to_shell(bytes);
            }
            Action::IncreaseFontSize => self.step_font_size(1),
            Action::DecreaseFontSize => self.step_font_size(-1),
            Action::ResetFontSize => self.set_font_size(self.config_font_size),
            Action::ClearScreen => self.clear_screen(),
            Action::ReloadConfig => self.reload_config(),
            Action::ToggleFullscreen => self.toggle_fullscreen(),
            Action::NewTab => self.new_tab(),
            Action::NewWorkspace => self.new_window(),
            Action::CloseWorkspace => self.close_window(self.windows.active_index()),
            Action::RenameWorkspace => self.start_window_rename(self.windows.active_index()),
            Action::NextWorkspace => self.activate_window(self.windows.next_index()),
            Action::PreviousWorkspace => self.activate_window(self.windows.previous_index()),
            Action::GotoWorkspace(position) => {
                self.activate_window(self.windows.index_at(usize::from(*position)));
            }
            Action::ToggleSidebar => self.toggle_sidebar(),
            Action::PeekSidebar => self.start_peek(),
            Action::CloseTab => self.close_tab(),
            Action::RenameTab => self.start_rename(self.tabs.active_index()),
            Action::NextTab => self.activate_tab(self.tabs.next_index()),
            Action::PreviousTab => self.activate_tab(self.tabs.previous_index()),
            Action::GotoTab(position) => {
                self.activate_tab(self.tabs.index_at(usize::from(*position)));
            }
            Action::JumpToPrompt(n) => {
                if lock(&self.terminal).jump_to_prompt(i32::from(*n)) {
                    self.window.request_redraw();
                }
            }
            Action::SelectCommandOutput => {
                // The row under the pointer, only while it is over the text.
                let row = self
                    .pointer_inside
                    .then(|| self.cell_under_pointer())
                    .flatten()
                    .map(|(row, _)| row);
                if lock(&self.terminal).select_command_output(row) {
                    self.window.request_redraw();
                }
            }
            Action::Search => self.open_search(),
            Action::OpenConfig => {
                tracing::debug!(?action, "action not implemented yet");
            }
            Action::ScrollUp
            | Action::ScrollDown
            | Action::ScrollToTop
            | Action::ScrollToBottom => {}
        }
    }

    /// Enters full screen on the monitor of the window, or leaves it. The state is the
    /// window's, so the green button of macOS and this action never disagree. On macOS
    /// winit makes it the native full screen, in a space of its own.
    /// Enters or leaves full screen, unless the system is still animating the last
    /// change: winit would keep the request and apply it after, and a few quick presses
    /// chained entering and leaving with sizes half applied. The green button is off
    /// during the animation too.
    fn toggle_fullscreen(&mut self) {
        let now = Instant::now();
        if fullscreen_busy(self.fullscreen_since, now) {
            tracing::debug!("full screen still changing: toggle ignored");
            return;
        }
        let next = match self.window.fullscreen() {
            Some(_) => None,
            None => Some(Fullscreen::Borderless(None)),
        };
        self.fullscreen_since = Some(now);
        self.window.set_fullscreen(next);
    }

    /// Changes the font size by `steps` points, within the limits.
    fn step_font_size(&mut self, steps: i32) {
        self.set_font_size(stepped_font_size(self.settings.font_size_pt, steps));
    }

    /// Uses `size_pt` as the font size until the configuration file changes the setting.
    fn set_font_size(&mut self, size_pt: f32) {
        let mut settings = self.settings.clone();
        settings.font_size_pt = size_pt;
        self.apply_settings(settings);
    }

    /// Forgets the history and asks the shell to clear the screen and draw its prompt
    /// again. The alternate screen has no history and belongs to the program.
    fn clear_screen(&mut self) {
        {
            let mut terminal = lock(&self.terminal);
            if terminal.alternate_screen() {
                return;
            }
            terminal.clear_history();
        }
        self.write_to_shell(b"\x0c");
        self.window.request_redraw();
    }

    /// What is typed is shown where it is typed: back to the live screen, and what was
    /// selected is not any more.
    fn show_what_is_typed(&self) {
        let mut terminal = lock(&self.terminal);
        let scrolled = terminal.scroll_to_bottom();
        let cleared = terminal.select_clear();
        if scrolled || cleared {
            self.window.request_redraw();
        }
    }

    /// Pastes the clipboard into the shell, asking first when it has several lines and
    /// the program did not ask for bracketed paste.
    fn paste_clipboard(&mut self) {
        let bracketed = lock(&self.terminal).input_modes().bracketed_paste;
        let bytes = paste::paste(
            &mut self.clipboard,
            bracketed,
            self.settings.paste_warn_lines,
            &mut dialog::confirm_paste,
        );
        if let Some(bytes) = bytes {
            self.show_what_is_typed();
            self.write_to_shell(&bytes);
        }
    }

    /// The cell under the pointer, if it is over the text.
    fn cell_under_pointer(&self) -> Option<(usize, usize)> {
        let cell = self.renderer.cell_metrics();
        pointer::cell_at(
            self.position,
            (cell.width, cell.height),
            self.renderer.grid_origin(),
            self.grid,
        )
    }

    /// Reports a mouse event to the program, if it listens to the mouse.
    fn send_mouse(&self, event: bamboo_input::MouseEvent) {
        let modes = lock(&self.terminal).input_modes();
        let mods = self.key_modifiers();
        if let Some(bytes) = pointer::mouse_bytes(event, mods, modes) {
            self.write_to_shell(&bytes);
        }
    }

    fn cursor_moved(&mut self, position: PhysicalPosition<f64>) {
        self.position = (position.x, position.y);
        self.pointer_inside = true;
        if !self.bar_press {
            // A move of the window by `drag_window` is over.
            self.set_movable(false);
        }
        if self.sidebar_drag {
            self.drag_sidebar();
            return;
        }
        if self.pane_drag.is_some() {
            self.drag_pane_divider();
            return;
        }
        self.update_bar_hover();
        self.update_link();
        if self.bar_drag.is_some() {
            self.drag_tab();
            return;
        }
        if self.entry_drag.is_some() {
            self.drag_entry();
            return;
        }
        if self.selector.dragging() {
            let metrics = self.renderer.cell_metrics();
            let (cell, edge) = pointer::drag_target(
                self.position,
                (metrics.width, metrics.height),
                self.renderer.grid_origin(),
                self.grid,
            );
            // Above or below the text the view moves on a timer, not with the moves.
            if pointer::drag_selection(&mut lock(&self.terminal), cell, edge, 0) {
                self.window.request_redraw();
            }
            if edge == pointer::Edge::Inside {
                self.autoscroll_at = None;
            } else if self.autoscroll_at.is_none() {
                self.autoscroll_at = Some(Instant::now());
            }
        }
        // Over the sidebar, also while it peeks over the grid, the program hears nothing.
        if !self.on_sidebar()
            && let Some(cell) = self.cell_under_pointer()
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
        // `cmd+click` on a link opens it, before the selection and the program (H11.2).
        if button == MouseButton::Left {
            match state {
                ElementState::Pressed if self.link.is_some() => {
                    self.open_link();
                    self.link_press = true;
                    return;
                }
                ElementState::Released if self.link_press => {
                    self.link_press = false;
                    return;
                }
                _ => {}
            }
        }
        // The edge of the sidebar takes the left button before what is on either side.
        if button == MouseButton::Left {
            match state {
                ElementState::Pressed if self.pointer_on_edge() => {
                    self.finish_rename();
                    self.sidebar_drag = true;
                    self.update_edge_cursor();
                    return;
                }
                ElementState::Released if self.sidebar_drag => {
                    self.sidebar_drag = false;
                    self.sidebar.release();
                    self.update_edge_cursor();
                    self.sidebar_settled();
                    return;
                }
                _ => {}
            }
            // Then a line between panes: it neither focuses, selects nor reaches the
            // program (H13.2 R9).
            if state == ElementState::Pressed
                && self.renaming.is_none()
                && let Some(divider) = self.divider_under_pointer()
            {
                self.start_pane_drag(vec![divider], MouseButton::Left);
                return;
            }
        }
        // The right button with the modifier drags the nearest edges of the pane under
        // the pointer (H13.2 R11).
        if button == MouseButton::Right
            && state == ElementState::Pressed
            && self.pane_drag.is_none()
            && self.renaming.is_none()
            && self.resize_modifier()
            && let Some(id) = self.resizable_pane_under_pointer()
        {
            let dividers = self.edge_dividers_under_pointer(id);
            self.start_pane_drag(dividers, MouseButton::Right);
            return;
        }
        if state == ElementState::Released
            && self
                .pane_drag
                .as_ref()
                .is_some_and(|drag| drag.button == button)
        {
            self.end_pane_drag();
            return;
        }
        if self.pane_drag.is_some() {
            // Other buttons while a line is held do nothing.
            return;
        }
        let on_sidebar = self.on_sidebar();
        let on_bar = self.on_tab_bar();
        if state == ElementState::Pressed
            && !on_sidebar
            && !on_bar
            && self.renaming.is_none()
            && let Some(id) = self.pane_under_pointer()
            && self
                .tabs
                .active()
                .is_some_and(|tab| tab.tree.focused() != id)
        {
            // A click on another pane gives it the focus and does nothing else: its
            // release is swallowed like one on the bar (H13.1 R9).
            self.focus_pane(id);
            self.bar_press = true;
            return;
        }
        if state == ElementState::Pressed && !on_sidebar && !on_bar {
            // A click on the terminal ends a search.
            self.close_search();
        }
        if state == ElementState::Pressed && self.renaming.is_some() {
            // A press on the field leaves it as it is; anywhere else it keeps the name
            // and then does what it does.
            let editing = self
                .renaming
                .as_ref()
                .and_then(Renaming::tab)
                .and_then(|id| self.tabs.position(|session| session.id == id));
            if on_bar && editing.is_some() && self.bar_hit() == editing.map(Hit::Tab) {
                self.bar_press = true;
                return;
            }
            let entry = self
                .renaming
                .as_ref()
                .and_then(Renaming::window)
                .and_then(|id| self.windows.position(|slot| slot.id == id));
            if on_sidebar
                && button == MouseButton::Left
                && entry.is_some()
                && self.sidebar_hit() == entry.map(SidebarHit::Entry)
            {
                self.bar_press = true;
                return;
            }
            self.finish_rename();
        }
        // The bar takes its clicks: they neither select nor reach the program.
        match state {
            ElementState::Pressed if on_sidebar => {
                self.bar_press = true;
                match button {
                    MouseButton::Left => self.sidebar_click(),
                    MouseButton::Right => self.sidebar_menu(),
                    MouseButton::Middle => {}
                }
                return;
            }
            ElementState::Pressed if on_bar => {
                self.bar_press = true;
                if button == MouseButton::Left {
                    self.tab_bar_click();
                }
                return;
            }
            ElementState::Released if self.bar_press => {
                self.bar_press = false;
                self.bar_drag = None;
                self.entry_drag = None;
                return;
            }
            _ => {}
        }
        if button == MouseButton::Left {
            self.select_with_left(state);
        }
        let event = match state {
            ElementState::Pressed => self.pointer.pressed(button, self.cell_under_pointer()),
            ElementState::Released => self.pointer.released(button),
        };
        if let Some(event) = event {
            self.send_mouse(event);
        }
    }

    /// The left button went down or up: starts or ends a selection when the button is not
    /// the program's.
    fn select_with_left(&mut self, state: ElementState) {
        match state {
            ElementState::Pressed => {
                let modes = lock(&self.terminal).input_modes();
                if !pointer::selects(modes, self.key_modifiers().shift) {
                    return;
                }
                let Some(cell) = self.cell_under_pointer() else {
                    return;
                };
                let kind = self.selector.press(cell, Instant::now());
                lock(&self.terminal).select_start(kind, cell.0, cell.1);
                self.window.request_redraw();
            }
            ElementState::Released => {
                self.selector.release();
                self.autoscroll_at = None;
            }
        }
    }

    fn mouse_wheel(&mut self, delta: MouseScrollDelta) {
        if self.resize_modifier()
            && let Some(id) = self.resizable_pane_under_pointer()
        {
            self.resize_with_wheel(id, delta);
            return;
        }
        if self.on_sidebar() {
            self.sidebar_wheel(delta);
            return;
        }
        if self.on_tab_bar() {
            self.bar_wheel(delta);
            return;
        }
        if let Some(id) = self.pane_under_pointer()
            && let Some(tab) = self.tabs.active()
            && tab.tree.focused() != id
        {
            // Over a pane without the focus the wheel goes through its history; its
            // program gets the mouse once it has the focus (H13.1 R10).
            let Some(terminal) = tab.session(id).map(|session| Arc::clone(&session.terminal))
            else {
                return;
            };
            let (lines, notch) = match delta {
                MouseScrollDelta::LineDelta(_, y) => (y, true),
                MouseScrollDelta::PixelDelta(position) => {
                    let height = self.renderer.cell_metrics().height.max(1);
                    ((position.y / f64::from(height)) as f32, false)
                }
            };
            let (modes, alternate) = {
                let terminal = lock(&terminal);
                (terminal.input_modes(), terminal.alternate_screen())
            };
            if pointer::wheel_scrolls_history(modes, alternate) {
                let rows = self.pointer.wheel(pointer::history_rows(lines, notch));
                if let Some(action) = pointer::wheel_action(rows)
                    && pointer::apply_scroll(action, &mut lock(&terminal))
                {
                    self.window.request_redraw();
                }
            }
            return;
        }
        let (lines, notch) = match delta {
            MouseScrollDelta::LineDelta(_, y) => (y, true),
            MouseScrollDelta::PixelDelta(position) => {
                let height = self.renderer.cell_metrics().height.max(1);
                ((position.y / f64::from(height)) as f32, false)
            }
        };
        let (modes, alternate) = {
            let terminal = lock(&self.terminal);
            (terminal.input_modes(), terminal.alternate_screen())
        };
        if pointer::wheel_scrolls_history(modes, alternate) {
            let rows = self.pointer.wheel(pointer::history_rows(lines, notch));
            if let Some(action) = pointer::wheel_action(rows)
                && pointer::apply_scroll(action, &mut lock(&self.terminal))
            {
                self.window.request_redraw();
            }
            return;
        }
        let lines = self.pointer.wheel(lines);
        if lines == 0 {
            return;
        }
        let cell = self
            .cell_under_pointer()
            .or(self.pointer.cell())
            .unwrap_or((0, 0));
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

/// Loads the fonts the settings ask for, with their features.
///
/// A family that is not installed is logged by name and left out; if none is installed the
/// system's monospace font is the main one. Returns the ones the title of the window tells
/// about: those named before the main font (see [`missing_before_main`]).
fn load_font(
    settings: &Settings,
    scale_factor: f64,
) -> Result<(Font, Vec<String>), bamboo_font::FontError> {
    let (mut font, missing) =
        Font::load_families(&settings.font_family, settings.font_size_pt, scale_factor)?;
    for family in &missing {
        tracing::warn!(family, "font family not found");
    }
    font.set_features(&settings.font_features);
    font.set_weights(settings.font_weights);
    font.set_metrics(settings.line_height, settings.letter_spacing_pt);
    Ok((font, missing_before_main(&settings.font_family, &missing)))
}

/// The font of the tab bar and the sidebar (`bar-font-family`): the font of the interface
/// of the system, or the family named, big enough that their text is
/// [`BAR_TEXT_EXTRA_PT`] bigger than [`BAR_TEXT_SCALE`] of `font-size`. Its size comes
/// from the configuration (`config_size_pt`), not from `cmd +` and `cmd -`. A family that
/// is not installed is logged and the system one is used; without either, the family,
/// weights and features of the terminal, without its `line-height` and `letter-spacing`.
/// `None` if not even that loads: the bars then use the font of the terminal.
fn load_bar_font(
    settings: &Settings,
    config_size_pt: f32,
    scale_factor: f64,
) -> Option<(Font, f32)> {
    let size_pt = config_size_pt + BAR_TEXT_EXTRA_PT / BAR_TEXT_SCALE;
    let named = settings.bar_font_family.as_deref().and_then(|family| {
        let font = Font::load_family(family, size_pt, scale_factor);
        if font.is_none() {
            tracing::warn!(family, "bar font family not found; the system one is used");
        }
        font
    });
    if let Some(font) = named.or_else(|| Font::load_system_ui(size_pt, scale_factor)) {
        return Some((font, size_pt));
    }
    let bar = Settings {
        font_size_pt: size_pt,
        line_height: 1.0,
        letter_spacing_pt: 0.0,
        ..settings.clone()
    };
    match load_font(&bar, scale_factor) {
        Ok((font, _)) => Some((font, size_pt)),
        Err(error) => {
            tracing::warn!(%error, "the bars keep the font of the terminal");
            None
        }
    }
}

/// How long a change of the blink phase takes to show with `style`.
/// The longest the system takes to animate a change of full screen; past it, a toggle
/// is taken even if the window never said it shows again.
const FULLSCREEN_SETTLE: Duration = Duration::from_secs(1);

/// Whether a change of full screen asked for at `since` may still be animating at `now`.
fn fullscreen_busy(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|since| now.saturating_duration_since(since) < FULLSCREEN_SETTLE)
}

/// Whether a window of `now` pixels is bigger than a surface of `surface`: as wide and
/// as tall at least, and not the same.
fn grew(surface: (u32, u32), now: (u32, u32)) -> bool {
    now != surface && now.0 >= surface.0 && now.1 >= surface.1
}

/// The shape of the pointer: the one that resizes on an edge, the hand on a link, the
/// text cursor over a pane and the arrow elsewhere (H8.11 R6).
fn pointer_icon(edge: Option<CursorIcon>, link: bool, over_pane: bool) -> CursorIcon {
    match edge {
        Some(edge) => edge,
        None if link => CursorIcon::Pointer,
        None if over_pane => CursorIcon::Text,
        None => CursorIcon::Default,
    }
}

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
/// The window size that fits the initial grid, its padding and the tab bar of `bar`
/// pixels exactly.
fn initial_window_size(
    font: &Font,
    scale_factor: f64,
    padding_pt: (f32, f32),
    (sidebar, bar): (u32, u32),
) -> PhysicalSize<u32> {
    let padding = scaled_padding(padding_pt, scale_factor);
    let (width, height) = grid_pixel_size(font.cell_metrics(), INITIAL_ROWS, INITIAL_COLS, padding);
    PhysicalSize::new(width + sidebar, height + bar)
}

/// The room to leave for the buttons of the window in the top row, in points: none in
/// full screen, where they are hidden, nor out of macOS.
fn title_buttons_pt(window: &Window) -> f32 {
    if cfg!(target_os = "macos") && window.fullscreen().is_none() {
        TITLE_BUTTONS_PT
    } else {
        0.0
    }
}

/// A window of the sidebar.
struct WindowSlot {
    /// What tells it apart while the windows move or close.
    id: u64,
    /// Its tabs, while it is not the one shown.
    tabs: Tabs<Tab>,
    /// The color of its icon, picked when it opens.
    icon: Rgb,
    /// The name it was given, shown instead of the folder of its active tab.
    name: Option<String>,
}

impl WindowSlot {
    /// A window with no tabs yet and an icon of a color at random, other than `avoid`
    /// (the one of the window before it).
    fn new(id: u64, avoid: Option<Rgb>) -> Self {
        Self {
            id,
            tabs: Tabs::default(),
            icon: random_icon_color(avoid),
            name: None,
        }
    }
}

/// A color of [`SIDEBAR_ICON_COLORS`] at random, other than `avoid`.
fn random_icon_color(avoid: Option<Rgb>) -> Rgb {
    use std::hash::{BuildHasher, Hasher};
    // Each `RandomState` has keys of its own: enough chance for a color.
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        hasher.write_u128(now.as_nanos());
    }
    pick_icon_color(hasher.finish(), avoid)
}

/// The color of [`SIDEBAR_ICON_COLORS`] that `random` picks, or the next one when that
/// one is `avoid`.
fn pick_icon_color(random: u64, avoid: Option<Rgb>) -> Rgb {
    let count = SIDEBAR_ICON_COLORS.len();
    let index = (random % count as u64) as usize;
    let color = SIDEBAR_ICON_COLORS[index];
    if Some(color) == avoid {
        SIDEBAR_ICON_COLORS[(index + 1) % count]
    } else {
        color
    }
}

/// Tells the program of `session` that it gained or lost the focus, if it asked to know.
fn report_focus(session: &Session, focused: bool) {
    let modes = session.terminal.lock().input_modes();
    if let Some(report) = pointer::focus_bytes(focused, modes) {
        session.write_all(report);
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

/// The key of a character key press without `shift` or `option`, if it is a character.
fn base_key(event: &KeyEvent) -> Option<winit::keyboard::SmolStr> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    match event.key_without_modifiers() {
        WinitKey::Character(text) => Some(text),
        _ => None,
    }
}

/// Converts a winit key event into the windowing-independent key type. `base` is the key
/// without modifiers (see [`base_key`]), which the kitty protocol needs.
fn translate_key<'a>(
    event: &'a KeyEvent,
    mods: Modifiers,
    base: Option<&'a str>,
    modes: bamboo_input::KeyModes,
) -> Option<Key<'a>> {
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
        WinitKey::Character(text) if mods.ctrl => {
            Key::Text(pointer::key_text(text.as_str(), base, mods, modes))
        }
        // Otherwise the text already reflects layout, shift and dead keys.
        WinitKey::Character(_) => {
            Key::Text(pointer::key_text(event.text.as_deref()?, base, mods, modes))
        }
        _ => return None,
    })
}

/// The combination a key press stands for. The key is the one without the effect of
/// `shift` or `option`, so `cmd+shift+,` is the same on every keyboard. The numeric keypad
/// has no keybindings.
fn trigger_of(event: &KeyEvent, mods: Modifiers) -> Option<Trigger> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    if event.location == KeyLocation::Numpad {
        return None;
    }
    if let WinitKey::Character(_) = &event.logical_key {
        return match event.key_without_modifiers() {
            WinitKey::Character(text) => Some(Trigger::new(
                bamboo_input::BindKey::from_text(text.as_str())?,
                mods.into(),
            )),
            _ => None,
        };
    }
    // The keys left are not characters, so the kitty protocol does not change them.
    let classic = bamboo_input::KeyModes::default();
    Trigger::from_key(translate_key(event, mods, None, classic)?, mods)
}

fn extend_move(action: ExtendAction) -> SelectionMove {
    match action {
        ExtendAction::Left => SelectionMove::Left,
        ExtendAction::Right => SelectionMove::Right,
        ExtendAction::Up => SelectionMove::Up,
        ExtendAction::Down => SelectionMove::Down,
    }
}

/// What the watcher follows: the places the main file may be, so that creating it counts,
/// and every file the configuration read.
fn watched_paths(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = bamboo_config::candidate_paths();
    for file in files {
        if !paths.contains(file) {
            paths.push(file.clone());
        }
    }
    paths
}

/// Starts watching the configuration file, and `SIGUSR2` as a way to reload by hand.
/// Neither is essential: without them the configuration is read only at startup.
fn start_config_watch(
    proxy: &EventLoopProxy<UserEvent>,
    pending: &Arc<AtomicBool>,
    files: &[PathBuf],
) -> Option<ConfigWatcher> {
    let signal_proxy = proxy.clone();
    if let Err(error) = watcher::on_reload_signal(move || {
        let _ = signal_proxy.send_event(UserEvent::ReloadConfig);
    }) {
        tracing::warn!(%error, "cannot listen for SIGUSR2; it will not reload the configuration");
    }
    let (proxy, pending) = (proxy.clone(), Arc::clone(pending));
    match watcher::watch(&watched_paths(files), move || {
        // One queued event is enough: the loop takes the next burst from the next one.
        if !pending.swap(true, Ordering::AcqRel) {
            let _ = proxy.send_event(UserEvent::ConfigChanged);
        }
    }) {
        Ok(watcher) => Some(watcher),
        Err(error) => {
            tracing::warn!(
                %error,
                "the configuration file is not watched; it is read at startup only"
            );
            None
        }
    }
}

/// Application state driven by the winit event loop.
pub struct App {
    proxy: EventLoopProxy<UserEvent>,
    settings: Settings,
    /// The mistakes of the configuration at startup, until the window shows them.
    warnings: Vec<bamboo_config::Warning>,
    /// The files the configuration read at startup; the first is the main one.
    config_files: Vec<PathBuf>,
    /// The window, `None` while Bamboo sits in the Dock without one (H12.5).
    gui: Option<Gui>,
    /// Whether the handler of the Dock icon is in place.
    reopen_installed: bool,
    error: Option<anyhow::Error>,
}

impl App {
    pub fn new(
        proxy: EventLoopProxy<UserEvent>,
        settings: Settings,
        warnings: Vec<bamboo_config::Warning>,
        config_files: Vec<PathBuf>,
    ) -> Self {
        Self {
            proxy,
            settings,
            warnings,
            config_files,
            gui: None,
            reopen_installed: false,
            error: None,
        }
    }

    /// Opens the window: with what was read at startup the first time, and reading the
    /// configuration again afterwards (H12.5 R5).
    fn open_window(&mut self, event_loop: &ActiveEventLoop) {
        match Gui::new(
            event_loop,
            self.proxy.clone(),
            &self.settings,
            std::mem::take(&mut self.warnings),
            &self.config_files,
        ) {
            Ok(gui) => self.gui = Some(gui),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    /// Reads the configuration again for a new window, as at startup.
    fn reread_config(&mut self) {
        let loaded = bamboo_config::read_config();
        for warning in &loaded.warnings {
            tracing::warn!("configuration: {warning}");
        }
        if let Some(config) = &loaded.config {
            self.settings = Settings::from_config(config);
        }
        crate::logging::set_level(&self.settings.log_level);
        self.warnings = loaded.warnings;
        self.config_files = loaded.files;
    }

    /// Closes the window with its spaces and their shells (H12.5 R1–R4): what it looked
    /// like is kept, what it had is not, and Bamboo stays in the Dock unless
    /// `quit-after-last-window-closed` says to end it.
    fn close_window(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gui) = self.gui.take() else {
            return;
        };
        gui.save_window();
        session_state::remove();
        gui.latency.report();
        // The configuration of the window, which may have changed since startup.
        self.settings = gui.settings.clone();
        // Dropping the `Gui` closes the window, ends the shells and lets go of the GPU.
        drop(gui);
        match closing::after_close(self.settings.quit_after_last_window_closed) {
            closing::AfterClose::Quit => event_loop.exit(),
            closing::AfterClose::StayInDock => {
                tracing::info!("window closed: Bamboo stays in the Dock");
            }
        }
    }

    /// Returns the error that stopped the application, if any.
    pub fn into_result(self) -> anyhow::Result<()> {
        self.error.map_or(Ok(()), Err)
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.reopen_installed {
            self.reopen_installed = true;
            crate::reopen::install(self.proxy.clone());
        }
        if self.gui.is_some() {
            return;
        }
        self.open_window(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::ShellExited(id, status) => {
                log_shell_exit(status);
                // Without a window, it is a shell of the one that closed.
                let Some(gui) = self.gui.as_mut() else {
                    return;
                };
                if !gui.close_session(id) {
                    // The shell of the last tab: the window closes with it.
                    self.close_window(event_loop);
                }
            }
            UserEvent::Reopen => match self.gui.as_ref() {
                Some(gui) => gui.bring_to_front(),
                None => {
                    tracing::info!("reopen: a new window");
                    self.reread_config();
                    self.open_window(event_loop);
                }
            },
            UserEvent::ConfigChanged => {
                if let Some(gui) = self.gui.as_mut() {
                    // The flag goes down first, like `output_pending`: a change right
                    // after raises a new event.
                    gui.config_pending.store(false, Ordering::Release);
                    gui.config_debounce.event(Instant::now());
                }
            }
            UserEvent::ReloadConfig => {
                // A signal before the window exists has nothing to reload.
                if let Some(gui) = self.gui.as_mut() {
                    tracing::info!("SIGUSR2: reloading the configuration");
                    gui.config_debounce.clear();
                    gui.reload_config();
                }
            }
            UserEvent::Output(id) => {
                if let Some(gui) = self.gui.as_mut() {
                    gui.session_output(id);
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(gui) = self.gui.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                // As closing every space: a program running in one is asked about.
                let running = gui.running_programs();
                if closing::should_close_all(&running, dialog::confirm_close_space) {
                    self.close_window(event_loop);
                }
                return;
            }
            WindowEvent::Resized(_) => gui.sync_size(),
            WindowEvent::Moved(_) => gui.update_refresh(),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                tracing::info!(scale_factor, "scale factor changed");
                gui.scale_factor_changed(scale_factor);
            }
            WindowEvent::Occluded(false) => {
                // The window shows again, also at the end of a change of full screen.
                gui.fullscreen_since = None;
                gui.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                gui.modifiers = modifiers.state();
                gui.left_option = modifiers.lalt_state() == ModifiersKeyState::Pressed;
                gui.right_option = modifiers.ralt_state() == ModifiersKeyState::Pressed;
                gui.peek_modifiers();
                gui.ime_modifiers();
                gui.update_link();
            }
            WindowEvent::Focused(focused) => gui.set_focused(focused),
            // The repeats of the key that holds the sidebar open do nothing.
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !(event.repeat && gui.peek.holds(event.physical_key)) =>
            {
                let off = gui.cursor_level < 1.0;
                gui.restart_blink();
                gui.key_showed_cursor = off;
                gui.handle_key(&event);
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released => {
                gui.key_released(event.physical_key);
            }
            WindowEvent::CursorMoved { position, .. } => gui.cursor_moved(position),
            WindowEvent::CursorLeft { .. } => gui.cursor_left(),
            WindowEvent::MouseInput { state, button, .. } => gui.mouse_input(state, button),
            WindowEvent::MouseWheel { delta, .. } => gui.mouse_wheel(delta),
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => {
                gui.set_preedit(preedit(&text, cursor));
            }
            WindowEvent::Ime(Ime::Disabled) => gui.set_preedit(None),
            WindowEvent::Ime(Ime::Commit(text)) => {
                // The composition ends with what it made.
                gui.set_preedit(None);
                gui.commit_text(&text);
            }
            WindowEvent::RedrawRequested => gui.redraw(),
            _ => {}
        }
        // `close_tab` on the last tab leaves the window empty: it closes with it.
        if gui.tabs.is_empty() {
            self.close_window(event_loop);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(gui) = self.gui.as_ref() {
            gui.save_state();
            gui.latency.report();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gui) = self.gui.as_mut() else {
            return;
        };
        if gui.config_debounce.due(Instant::now()) {
            gui.reload_config();
        }
        gui.check_title_buttons();
        // Wake up only for the next blink or the end of a burst of changes to the
        // configuration file; with nothing pending, sleep until an event.
        let deadline = [
            gui.advance_blink(),
            gui.config_debounce.deadline(),
            gui.advance_sequence(),
            gui.advance_notice(),
            gui.advance_titles(),
            gui.advance_bar_scroll(),
            gui.advance_sidebar(),
            gui.advance_sidebar_scroll(),
            gui.advance_peek(),
            gui.advance_sync(),
            gui.advance_frame(),
            gui.advance_autoscroll(),
            gui.advance_pane_glide(),
        ]
        .into_iter()
        .flatten()
        .min();
        event_loop.set_control_flow(match deadline {
            Some(deadline) => ControlFlow::WaitUntil(deadline),
            None => ControlFlow::Wait,
        });
    }
}

#[cfg(test)]
mod option_tests {
    #[test]
    fn the_icon_color_comes_from_the_list_and_is_not_the_one_before() {
        let colors = bamboo_render::SIDEBAR_ICON_COLORS;
        for random in 0..colors.len() as u64 * 3 {
            let color = super::pick_icon_color(random, None);
            assert!(colors.contains(&color));
            let other = super::pick_icon_color(random, Some(color));
            assert_ne!(other, color);
            assert!(colors.contains(&other));
        }
        // At random, more than one color comes out.
        let picked: std::collections::HashSet<_> = (0..64)
            .map(|_| {
                let color = super::random_icon_color(None);
                (color.r, color.g, color.b)
            })
            .collect();
        assert!(picked.len() > 1);
    }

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
    fn a_toggle_of_full_screen_waits_for_the_last_one() {
        let now = Instant::now();
        assert!(!fullscreen_busy(None, now));
        assert!(fullscreen_busy(Some(now), now + Duration::from_millis(300)));
        assert!(!fullscreen_busy(Some(now), now + FULLSCREEN_SETTLE));
    }

    #[test]
    fn only_a_window_that_grew_is_resized_before_its_event() {
        assert!(grew((1904, 1306), (3420, 2146)), "entering full screen");
        assert!(!grew((3420, 2146), (1904, 1306)), "leaving it");
        assert!(!grew((1904, 1306), (1904, 1306)));
        assert!(!grew((1904, 1306), (2000, 1200)), "wider but shorter");
        assert!(grew((1904, 1306), (1904, 1400)));
    }

    #[test]
    fn the_pointer_is_the_text_cursor_over_a_pane_and_the_arrow_elsewhere() {
        assert_eq!(pointer_icon(None, false, true), CursorIcon::Text);
        assert_eq!(pointer_icon(None, false, false), CursorIcon::Default);
        assert_eq!(
            pointer_icon(None, true, true),
            CursorIcon::Pointer,
            "a link"
        );
        for over_pane in [false, true] {
            assert_eq!(
                pointer_icon(Some(CursorIcon::ColResize), true, over_pane),
                CursorIcon::ColResize,
                "an edge wins"
            );
        }
    }

    #[test]
    fn the_cursor_blinks_on_and_off_by_default() {
        assert_eq!(BlinkStyle::default(), BlinkStyle::Blink);
        assert_eq!(blink_transition(BlinkStyle::Blink), Duration::ZERO);
    }

    #[test]
    fn the_expand_style_has_a_transition() {
        assert_eq!(blink_transition(BlinkStyle::Expand), EXPAND_TRANSITION);
    }
}
