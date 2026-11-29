use std::path::PathBuf;
use std::time::Duration;

use crate::Color;
use bamboo_input::KeybindEntry;

/// The shape of the cursor at startup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Block,
    Bar,
    Underline,
}

/// How the cursor blinks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlinkStyle {
    /// On and off.
    #[default]
    Blink,
    /// It shrinks to nothing from its center and grows back.
    Expand,
}

/// What happens to a ligature when the cursor is over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LigaturesCursor {
    /// The ligature stays whole.
    #[default]
    Keep,
    /// Its characters are drawn apart, to edit them.
    Break,
}

/// Whether the windows of the sidebar and their tabs are saved when Bamboo closes and
/// opened again when it opens (H11.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveState {
    Always,
    /// Nothing is saved, and what was is removed.
    #[default]
    Never,
}

/// Where the shell of a new tab starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WorkingDirectory {
    /// The directory of the active tab.
    #[default]
    Inherit,
    /// The home directory.
    Home,
    /// A folder: absolute, or `~` and `~/…` for the home directory, kept as written.
    Path(PathBuf),
}

/// Whether Bamboo injects its zsh integration into the shell of a new session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShellIntegration {
    /// Injected when the program of the shell is named `zsh`.
    #[default]
    Auto,
    /// Injected whatever the name of the program.
    Zsh,
    /// Never injected; `bamboo.zsh` can still be loaded by hand.
    None,
}

/// An OpenType feature turned on or off, such as `liga` or `-calt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    /// The four ASCII bytes of the feature tag.
    pub tag: [u8; 4],
    pub enabled: bool,
}

impl Feature {
    /// Parses `liga`, `+liga` or `-liga`. The tag is four ASCII letters or digits.
    pub fn parse(text: &str) -> Option<Self> {
        let (enabled, tag) = match text.as_bytes().first()? {
            b'-' => (false, &text[1..]),
            b'+' => (true, &text[1..]),
            _ => (true, text),
        };
        let tag: [u8; 4] = tag.as_bytes().try_into().ok()?;
        tag.iter()
            .all(u8::is_ascii_alphanumeric)
            .then_some(Self { tag, enabled })
    }

    /// The text that [`Feature::parse`] reads back.
    pub fn text(self) -> String {
        let tag = String::from_utf8_lossy(&self.tag);
        if self.enabled {
            tag.into_owned()
        } else {
            format!("-{tag}")
        }
    }
}

/// The features on by default: contextual alternates and standard ligatures.
pub(crate) fn default_features() -> Vec<Feature> {
    ["calt", "liga"]
        .iter()
        .filter_map(|tag| Feature::parse(tag))
        .collect()
}

/// The settings of the `.conf` file that Bamboo applies.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The families asked for. Read and validated, not applied yet.
    pub font_family: Vec<String>,
    /// The OpenType features to shape text with, in order; the last one for a tag wins.
    pub font_features: Vec<Feature>,
    pub font_ligatures_cursor: LigaturesCursor,
    /// Font size in points.
    pub font_size: f32,
    /// The weight of normal text, from 1 to 1000 (400 is regular).
    pub font_weight: u16,
    /// The weight of bold text, from 1 to 1000 (700 is bold).
    pub font_weight_bold: u16,
    /// Multiplies the height of a cell.
    pub line_height: f32,
    /// Width added to every cell, in points.
    pub letter_spacing: f32,
    /// The most rows of history kept; `0` keeps none.
    pub scrollback_lines: u32,
    /// The most bytes of history kept, compressed; `0` keeps none.
    pub scrollback_limit: u64,
    /// From how many lines a paste asks for confirmation; `0` never asks.
    pub paste_warn_lines: u32,
    pub background: Color,
    pub foreground: Color,
    /// `None` follows the foreground.
    pub cursor_color: Option<Color>,
    /// `None` is the foreground at 30 % over the background.
    pub selection_background: Option<Color>,
    /// The background of the matches of a search; `None` is color 3 of the palette.
    pub search_background: Option<Color>,
    /// The background of the current match of a search.
    pub search_current_background: Color,
    /// The 256-color palette: 16 ANSI colors, the 6×6×6 cube and 24 grays.
    pub palette: [Color; 256],
    /// Horizontal and vertical window padding, in points.
    pub padding: (u32, u32),
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub cursor_blink_style: BlinkStyle,
    /// How much of the default background shows, from 0 (invisible) to 1 (opaque).
    pub background_opacity: f32,
    /// The blur intensity behind the window, from 0 (none) to 100.
    pub background_blur: u32,
    /// The lines of `keybind`, in the order they were read, to apply over the default
    /// keybindings.
    pub keybinds: Vec<KeybindEntry>,
    /// How long a sequence of shortcuts waits for its next step; zero waits for ever.
    pub keybind_sequence_timeout: Duration,
    /// How long a brief notice (`Copied`) stays on the screen; zero shows none.
    pub notice_duration: Duration,
    /// The narrowest a tab gets, in cells, before the bar scrolls.
    pub tab_min_width: u32,
    /// The family of the text of the tab bar and the sidebar; `None` is the font of the
    /// interface of the system (`bar-font-family = system`).
    pub bar_font_family: Option<String>,
    /// How long the sidebar takes to fold or unfold; zero is at once.
    pub sidebar_animation: Duration,
    /// Whether the sidebar is shown; hidden, it only peeks.
    pub sidebar_visible: bool,
    /// The line under a tab in the background that wrote something; `None` is the
    /// color 4 of the palette.
    pub tab_activity_color: Option<Color>,
    /// The zone of the tabs; `None` is a tint of the background.
    pub tab_bar_background: Option<Color>,
    /// The border of the active tab; `None` is a tint of the background.
    pub tab_bar_border: Option<Color>,
    /// The radius of the corners of the boxes of the bars, in points (H8.11).
    pub bar_radius: f32,
    /// The width of every border of the bars, in points; 0 draws none (H8.11).
    pub bar_border_width: f32,
    /// The radius of the corners of the icons of the sidebar, in points (H8.11).
    pub sidebar_icon_radius: f32,
    /// The border of the icons of the sidebar; `None` draws none (H8.11).
    pub sidebar_icon_border: Option<Color>,
    /// `pane-border`: whether each pane is drawn inside a rounded border (H13.1).
    pub pane_border: bool,
    /// The border of the active pane; `None` is the one of the active tab.
    pub pane_border_color: Option<Color>,
    /// The border of the other panes; `None` mixes the active one with the background.
    pub pane_border_inactive_color: Option<Color>,
    /// The width of the border of a pane, in points.
    pub pane_border_width: f32,
    /// The radius of the corners of a pane, in points.
    pub pane_border_radius: f32,
    /// The room around each pane, in points: between two panes and to the edges.
    pub pane_gap: f32,
    /// How opaque the zone of the tabs is, from 0 to 1; `None` follows
    /// `background-opacity`.
    pub tab_bar_opacity: Option<f32>,
    /// The title of each tab, with its variables: a valid
    /// [`TitleFormat`](bamboo_ui::TitleFormat).
    pub tab_title_format: String,
    pub working_directory: WorkingDirectory,
    /// `window-save-state`.
    pub save_state: SaveState,
    /// `log-level`: what Bamboo logs, as `BAMBOO_LOG` takes it.
    pub log_level: String,
    /// `quit-after-last-window-closed`: closing the window ends Bamboo.
    pub quit_after_last_window_closed: bool,
    pub shell_integration: ShellIntegration,
}

/// The 16 ANSI colors: eight normal, then eight bright.
const ANSI: [u32; 16] = [
    0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6, // normal
    0x414868, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5, // bright
];

/// The six intensities of each channel of the 6×6×6 color cube.
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// The default palette.
pub(crate) fn default_palette() -> [Color; 256] {
    let mut palette = [Color::default(); 256];
    for (index, entry) in palette.iter_mut().enumerate() {
        *entry = match index {
            0..=15 => Color::from_hex(ANSI[index]),
            16..=231 => {
                let n = index - 16;
                Color {
                    r: CUBE_LEVELS[n / 36],
                    g: CUBE_LEVELS[n / 6 % 6],
                    b: CUBE_LEVELS[n % 6],
                }
            }
            _ => {
                let gray = 8 + 10 * (index - 232) as u8;
                Color {
                    r: gray,
                    g: gray,
                    b: gray,
                }
            }
        };
    }
    palette
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_family: Vec::new(),
            font_features: default_features(),
            font_ligatures_cursor: LigaturesCursor::Keep,
            font_size: 14.0,
            font_weight: 400,
            font_weight_bold: 700,
            line_height: 1.0,
            letter_spacing: 0.0,
            scrollback_lines: 10_000,
            scrollback_limit: 10 << 20,
            paste_warn_lines: 2,
            background: Color::from_hex(0x1a1b26),
            foreground: Color::from_hex(0xc0caf5),
            cursor_color: None,
            selection_background: None,
            search_background: None,
            search_current_background: Color::from_hex(0xff9e64),
            palette: default_palette(),
            padding: (8, 6),
            cursor_shape: CursorShape::Block,
            cursor_blink: true,
            cursor_blink_style: BlinkStyle::Blink,
            background_opacity: 1.0,
            background_blur: 0,
            keybinds: Vec::new(),
            keybind_sequence_timeout: Duration::from_millis(1000),
            notice_duration: Duration::from_millis(500),
            tab_min_width: bamboo_ui::TAB_MIN_WIDTH as u32,
            bar_font_family: None,
            sidebar_animation: Duration::from_millis(150),
            sidebar_visible: true,
            tab_activity_color: None,
            tab_bar_background: None,
            tab_bar_border: None,
            bar_radius: 6.0,
            bar_border_width: 1.0,
            sidebar_icon_radius: 4.0,
            sidebar_icon_border: None,
            pane_border: true,
            pane_border_color: None,
            pane_border_inactive_color: None,
            pane_border_width: 1.0,
            pane_border_radius: 8.0,
            pane_gap: 4.0,
            tab_bar_opacity: None,
            tab_title_format: bamboo_ui::DEFAULT_TITLE_FORMAT.to_string(),
            working_directory: WorkingDirectory::Inherit,
            save_state: SaveState::Never,
            log_level: "info".to_string(),
            quit_after_last_window_closed: false,
            shell_integration: ShellIntegration::Auto,
        }
    }
}

impl Config {
    /// The cursor color: the one set, or the foreground.
    pub fn cursor_color(&self) -> Color {
        self.cursor_color.unwrap_or(self.foreground)
    }

    /// The line of activity under a tab: the one set, or the blue of the palette, which
    /// follows the theme.
    pub fn tab_activity_color(&self) -> Color {
        self.tab_activity_color.unwrap_or(self.palette[4])
    }

    /// The background of the matches of a search: the one set, or color 3 of the palette
    /// (yellow).
    pub fn search_background(&self) -> Color {
        self.search_background.unwrap_or(self.palette[3])
    }

    /// The background of the selected cells: the one set, or the foreground at 30 % over
    /// the background, which reads with any theme.
    pub fn selection_background(&self) -> Color {
        self.selection_background.unwrap_or_else(|| {
            let mix = |fg: u8, bg: u8| ((u32::from(fg) * 3 + u32::from(bg) * 7 + 5) / 10) as u8;
            Color {
                r: mix(self.foreground.r, self.background.r),
                g: mix(self.foreground.g, self.background.g),
                b: mix(self.foreground.b, self.background.b),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_what_the_application_used_before() {
        let config = Config::default();
        assert_eq!(config.font_size, 14.0);
        assert_eq!((config.font_weight, config.font_weight_bold), (400, 700));
        assert_eq!((config.line_height, config.letter_spacing), (1.0, 0.0));
        assert_eq!(config.scrollback_lines, 10_000);
        assert_eq!(config.paste_warn_lines, 2);
        assert_eq!(config.background, Color::from_hex(0x1a1b26));
        assert_eq!(config.foreground, Color::from_hex(0xc0caf5));
        assert_eq!(config.cursor_color(), Color::from_hex(0xc0caf5));
        assert_eq!(config.padding, (8, 6));
        assert_eq!(config.cursor_shape, CursorShape::Block);
        assert!(config.cursor_blink);
        assert_eq!(config.cursor_blink_style, BlinkStyle::Blink);
        assert_eq!(config.background_opacity, 1.0);
        assert_eq!(config.background_blur, 0);
        assert!(config.font_family.is_empty());
        assert_eq!(config.font_ligatures_cursor, LigaturesCursor::Keep);
        assert_eq!(
            config
                .font_features
                .iter()
                .map(|f| f.text())
                .collect::<Vec<_>>(),
            ["calt", "liga"]
        );
    }

    #[test]
    fn features_parse_with_an_optional_sign() {
        let on = Feature::parse("liga").unwrap();
        assert_eq!((on.tag, on.enabled), (*b"liga", true));
        assert_eq!(Feature::parse("+ss01").unwrap().text(), "ss01");
        assert_eq!(Feature::parse("-calt").unwrap().text(), "-calt");
        for bad in ["", "-", "lig", "ligas", "li ga", "--liga", "lïga"] {
            assert_eq!(Feature::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_activity_line_is_the_blue_of_the_palette_until_it_is_set() {
        let mut config = Config::default();
        assert_eq!(config.tab_activity_color(), Color::from_hex(0x7aa2f7));
        config.palette[4] = Color::from_hex(0x0000ff);
        assert_eq!(config.tab_activity_color(), Color::from_hex(0x0000ff));
        config.tab_activity_color = Some(Color::from_hex(0xff0000));
        assert_eq!(config.tab_activity_color(), Color::from_hex(0xff0000));
    }

    #[test]
    fn the_cursor_follows_the_foreground_until_it_is_set() {
        let mut config = Config {
            foreground: Color::from_hex(0x112233),
            ..Config::default()
        };
        assert_eq!(config.cursor_color(), Color::from_hex(0x112233));
        config.cursor_color = Some(Color::from_hex(0xaabbcc));
        assert_eq!(config.cursor_color(), Color::from_hex(0xaabbcc));
    }

    #[test]
    fn the_selection_is_the_foreground_at_30_percent_over_the_background_until_it_is_set() {
        let mut config = Config {
            foreground: Color::from_hex(0xffffff),
            background: Color::from_hex(0x000000),
            ..Config::default()
        };
        assert_eq!(config.selection_background(), Color::from_hex(0x4d4d4d));
        config.selection_background = Some(Color::from_hex(0x112233));
        assert_eq!(config.selection_background(), Color::from_hex(0x112233));
    }

    #[test]
    fn the_default_palette_has_the_ansi_cube_and_grays() {
        let palette = default_palette();
        assert_eq!(palette[0], Color::from_hex(0x15161e));
        assert_eq!(palette[1], Color::from_hex(0xf7768e));
        assert_eq!(palette[15], Color::from_hex(0xc0caf5));
        assert_eq!(palette[16], Color::from_hex(0x000000));
        assert_eq!(palette[21], Color::from_hex(0x0000ff));
        assert_eq!(palette[196], Color::from_hex(0xff0000));
        assert_eq!(palette[231], Color::from_hex(0xffffff));
        assert_eq!(palette[232], Color::from_hex(0x080808));
        assert_eq!(palette[255], Color::from_hex(0xeeeeee));
    }
}
