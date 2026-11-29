//! What the application takes from the configuration, in the types of the renderer and
//! the terminal.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bamboo_config::{
    BlinkStyle as ConfigBlinkStyle, Config, CursorShape, LigaturesCursor, SaveState,
    ShellIntegration, Warning, WorkingDirectory,
};
use bamboo_font::{Feature, Weights};
use bamboo_input::{Keybinds, Platform};
use bamboo_render::{BlinkStyle, Palette, Rgb, TabBarStyle};
use bamboo_term::{CursorShape as TermCursorShape, CursorStyle};
use bamboo_ui::TitleFormat;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The font families in order of preference: the first is the main font and the rest
    /// are looked up for the characters it lacks. Empty is the system's monospace font.
    pub font_family: Vec<String>,
    /// The family of the tab bar and the sidebar; `None` is the font of the interface of
    /// the system.
    pub bar_font_family: Option<String>,
    /// The OpenType features text is shaped with.
    pub font_features: Vec<Feature>,
    /// The cursor breaks the ligature it is over (`font-ligatures-cursor = break`).
    pub break_ligatures_at_cursor: bool,
    pub font_size_pt: f32,
    /// The weight of normal and of bold text (`font-weight`, `font-weight-bold`).
    pub font_weights: Weights,
    /// Multiplies the height of a cell (`line-height`).
    pub line_height: f32,
    /// Width added to a cell, in points (`letter-spacing`).
    pub letter_spacing_pt: f32,
    /// The most rows of history kept (`scrollback-lines`).
    pub scrollback_lines: usize,
    /// The most bytes of history kept, compressed (`scrollback-limit`).
    pub scrollback_limit: usize,
    /// From how many lines a paste asks for confirmation; `0` never asks.
    pub paste_warn_lines: usize,
    /// The keybindings: the defaults with the lines of `keybind` applied. It is built
    /// again with each reload and shared.
    pub keybinds: Arc<Keybinds>,
    /// How long a sequence of shortcuts waits for its next step (`keybind-sequence-timeout`);
    /// `None` waits for ever.
    pub sequence_timeout: Option<Duration>,
    /// How long a brief notice stays; `None` shows none.
    pub notice_duration: Option<Duration>,
    /// The background of the selected cells (`selection-background`).
    pub selection: Rgb,
    /// The backgrounds of the matches of a search and of the current one
    /// (`search-background`, `search-current-background`).
    pub search: (Rgb, Rgb),
    /// Horizontal and vertical window padding, in points.
    pub padding_pt: (f32, f32),
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub palette: Palette,
    pub cursor_style: CursorStyle,
    /// How the cursor blinks, when it does.
    pub blink_style: BlinkStyle,
    /// How much of the default background shows, from 0 to 1.
    pub opacity: f32,
    /// The blur intensity behind the window, from 0 (none) to 100.
    pub blur: u32,
    /// The title of each tab (`tab-title-format`).
    pub tab_title: TitleFormat,
    /// The line under a tab with activity (`tab-activity-color`).
    pub tab_activity: Rgb,
    /// The colors and the opacity of the bar (`tab-bar-background`, `tab-bar-border`,
    /// `tab-bar-opacity`).
    pub tab_bar_style: TabBarStyle,
    /// The borders and the room of the panes (H13.1).
    pub panes: PaneStyle,
    /// The narrowest a tab gets, in cells (`tab-min-width`).
    pub tab_min_width: usize,
    /// How long the sidebar takes to fold or unfold (`sidebar-animation`).
    pub sidebar_animation: Duration,
    /// Whether the sidebar is shown (`sidebar-visible`); hidden, it only peeks.
    pub sidebar_visible: bool,
    /// Where the shell of a new tab starts; read when one opens, so a change needs no
    /// action.
    pub working_directory: WorkingDirectory,
    /// Whether the windows and tabs are saved when Bamboo closes and opened again
    /// (`window-save-state`); read when it closes and when it opens.
    pub save_state: SaveState,
    /// What is logged (`log-level`), unless `BAMBOO_LOG` says; applied when it changes.
    pub log_level: String,
    /// Closing the window ends Bamboo (`quit-after-last-window-closed`, H12.5).
    pub quit_after_last_window_closed: bool,
    /// Whether a new session gets the zsh integration; read when one opens.
    pub shell_integration: ShellIntegration,
}

fn rgb(color: bamboo_config::Color) -> Rgb {
    Rgb {
        r: color.r,
        g: color.g,
        b: color.b,
    }
}

/// The title of the window: `Bamboo`, or what says the configuration has mistakes.
///
/// It is the only place the application shows them besides the log: it has no interface
/// of its own yet. A mistake in a file other than `main` (one that was included) says
/// which file, because its line number is of that file.
pub fn window_title(warnings: &[Warning], main: Option<&Path>) -> String {
    match warnings {
        [] => "Bamboo".to_string(),
        [warning] => {
            let other = warning
                .file
                .as_deref()
                .filter(|file| Some(*file) != main)
                .and_then(|file| file.file_name())
                .map(|name| name.to_string_lossy().into_owned());
            match (warning.line, other) {
                (Some(line), Some(name)) => format!(
                    "Bamboo: configuration error, {name}:{line}: {}",
                    warning.message
                ),
                (Some(line), None) => format!(
                    "Bamboo: configuration error, line {line}: {}",
                    warning.message
                ),
                (None, _) => format!("Bamboo: configuration error: {}", warning.message),
            }
        }
        many => format!(
            "Bamboo: {} configuration errors (run bamboo +validate-config)",
            many.len()
        ),
    }
}

/// The missing families the window must tell about: the ones `families` names before the
/// font that ended up as the main one, which the user wanted to see and does not. If none
/// was found, all of them. A fallback family that is missing only goes to the log.
pub fn missing_before_main(families: &[String], missing: &[String]) -> Vec<String> {
    families
        .iter()
        .take_while(|family| missing.contains(family))
        .cloned()
        .collect()
}

/// [`window_title`] plus the font families `font-family` names that are not installed,
/// each by its name: they are not configuration errors, so they are not counted with
/// them and `bamboo +validate-config` does not know them.
pub fn window_title_with_fonts(
    warnings: &[Warning],
    missing: &[String],
    main: Option<&Path>,
) -> String {
    let title = window_title(warnings, main);
    let fonts = match missing {
        [] => return title,
        [family] => format!("font family not found: {family}"),
        many => format!("fonts not found: {}", many.join(", ")),
    };
    if warnings.is_empty() {
        format!("{title}: {fonts}")
    } else {
        format!("{title}; {fonts}")
    }
}

/// The smallest and the largest size the font keybindings reach, in points.
pub const MIN_FONT_SIZE_PT: f32 = 6.0;
pub const MAX_FONT_SIZE_PT: f32 = 72.0;

/// The keybindings of the platform with the lines of `keybind` of `config` on top: the
/// table the window uses, and the one `bamboo +list-keybinds` prints.
pub fn keybinds_of(config: &Config) -> Keybinds {
    Keybinds::with_directives(Keybinds::defaults(Platform::current()), &config.keybinds)
}

/// The size one step of `increase_font_size` (`+1`) or `decrease_font_size` (`-1`) gives.
pub fn stepped_font_size(current: f32, steps: i32) -> f32 {
    (current + steps as f32).clamp(MIN_FONT_SIZE_PT, MAX_FONT_SIZE_PT)
}

/// The size to use after a reload. `file_before` and `file_now` are the `font-size` the
/// configuration gave before and now, and `current` is the size in use, which the
/// keybindings may have changed: it stays unless the file changed the setting.
pub fn size_after_reload(file_before: f32, file_now: f32, current: f32) -> f32 {
    if file_now == file_before {
        current
    } else {
        file_now
    }
}

/// How the panes of a tab are drawn (H13.1): their borders and the room around them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneStyle {
    /// `pane-border`.
    pub border: bool,
    /// The border of the pane with the focus; `None` follows the one of the tabs.
    pub color: Option<Rgb>,
    /// The border of the others; `None` mixes the first with the background.
    pub inactive: Option<Rgb>,
    pub width_pt: f32,
    pub radius_pt: f32,
    pub gap_pt: f32,
}

/// What differs between two [`Settings`], so a reload touches only that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// The default colors, the cursor color or the palette.
    pub colors: bool,
    pub padding: bool,
    /// The size or the family: the font and the glyph atlas are built again.
    pub font_size: bool,
    /// The height or the width of the cell: `line-height` or `letter-spacing`.
    pub font_metrics: bool,
    /// The weight of normal or bold text.
    pub font_weight: bool,
    pub font_family: bool,
    pub bar_font_family: bool,
    pub font_features: bool,
    pub ligatures_cursor: bool,
    /// The size of the history.
    pub scrollback: bool,
    /// The size of a paste that asks for confirmation.
    pub paste_warn: bool,
    /// The table of keybindings.
    pub keybinds: bool,
    /// How long a sequence of shortcuts waits.
    pub sequence_timeout: bool,
    /// How long a brief notice stays.
    pub notice_duration: bool,
    pub cursor_style: bool,
    pub blink_style: bool,
    pub opacity: bool,
    pub blur: bool,
    /// The format of the titles of the tabs.
    pub tab_title: bool,
    /// How narrow the tabs get.
    pub tab_min_width: bool,
    /// How long the sidebar glides.
    pub sidebar_animation: bool,
    /// Whether the sidebar is shown or hidden.
    pub sidebar_visible: bool,
    /// The borders or the room of the panes.
    pub panes: bool,
}

impl Changes {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

impl Settings {
    /// Whether the window has to be transparent: only with a background that is not
    /// opaque, so an opaque window costs no compositing.
    pub fn transparent(&self) -> bool {
        self.opacity < 1.0
    }
}

impl Settings {
    /// What has to be applied to go from `self` to `new`.
    pub fn diff(&self, new: &Settings) -> Changes {
        Changes {
            colors: self.background != new.background
                || self.foreground != new.foreground
                || self.cursor != new.cursor
                || self.selection != new.selection
                || self.search != new.search
                || self.tab_activity != new.tab_activity
                || self.tab_bar_style != new.tab_bar_style
                || self.palette != new.palette,
            padding: self.padding_pt != new.padding_pt,
            font_size: self.font_size_pt != new.font_size_pt,
            font_metrics: self.line_height != new.line_height
                || self.letter_spacing_pt != new.letter_spacing_pt,
            font_weight: self.font_weights != new.font_weights,
            font_family: self.font_family != new.font_family,
            bar_font_family: self.bar_font_family != new.bar_font_family,
            font_features: self.font_features != new.font_features,
            ligatures_cursor: self.break_ligatures_at_cursor != new.break_ligatures_at_cursor,
            scrollback: self.scrollback_lines != new.scrollback_lines
                || self.scrollback_limit != new.scrollback_limit,
            paste_warn: self.paste_warn_lines != new.paste_warn_lines,
            keybinds: self.keybinds != new.keybinds,
            sequence_timeout: self.sequence_timeout != new.sequence_timeout,
            notice_duration: self.notice_duration != new.notice_duration,
            cursor_style: self.cursor_style != new.cursor_style,
            blink_style: self.blink_style != new.blink_style,
            opacity: self.opacity != new.opacity,
            blur: self.blur != new.blur,
            tab_title: self.tab_title != new.tab_title,
            tab_min_width: self.tab_min_width != new.tab_min_width,
            sidebar_animation: self.sidebar_animation != new.sidebar_animation,
            sidebar_visible: self.sidebar_visible != new.sidebar_visible,
            panes: self.panes != new.panes,
        }
    }

    pub fn from_config(config: &Config) -> Self {
        let mut colors = [Rgb::from_hex(0); 256];
        for (target, color) in colors.iter_mut().zip(&config.palette) {
            *target = rgb(*color);
        }
        Self {
            font_family: config.font_family.clone(),
            bar_font_family: config.bar_font_family.clone(),
            font_features: config
                .font_features
                .iter()
                .map(|feature| Feature {
                    tag: feature.tag,
                    enabled: feature.enabled,
                })
                .collect(),
            break_ligatures_at_cursor: config.font_ligatures_cursor == LigaturesCursor::Break,
            font_size_pt: config.font_size,
            font_weights: Weights {
                normal: config.font_weight,
                bold: config.font_weight_bold,
            },
            line_height: config.line_height,
            letter_spacing_pt: config.letter_spacing,
            scrollback_lines: config.scrollback_lines as usize,
            scrollback_limit: usize::try_from(config.scrollback_limit).unwrap_or(usize::MAX),
            paste_warn_lines: config.paste_warn_lines as usize,
            sequence_timeout: Some(config.keybind_sequence_timeout)
                .filter(|timeout| !timeout.is_zero()),
            notice_duration: Some(config.notice_duration).filter(|duration| !duration.is_zero()),
            keybinds: Arc::new(keybinds_of(config)),
            selection: rgb(config.selection_background()),
            search: (
                rgb(config.search_background()),
                rgb(config.search_current_background),
            ),
            padding_pt: (config.padding.0 as f32, config.padding.1 as f32),
            background: rgb(config.background),
            foreground: rgb(config.foreground),
            cursor: rgb(config.cursor_color()),
            palette: Palette::new(colors),
            cursor_style: CursorStyle {
                shape: match config.cursor_shape {
                    CursorShape::Block => TermCursorShape::Block,
                    CursorShape::Bar => TermCursorShape::Bar,
                    CursorShape::Underline => TermCursorShape::Underline,
                },
                blinking: config.cursor_blink,
            },
            blink_style: match config.cursor_blink_style {
                ConfigBlinkStyle::Blink => BlinkStyle::Blink,
                ConfigBlinkStyle::Expand => BlinkStyle::Expand,
            },
            opacity: config.background_opacity,
            blur: config.background_blur,
            // The configuration only keeps formats that read.
            tab_title: TitleFormat::parse(&config.tab_title_format).unwrap_or_default(),
            tab_activity: rgb(config.tab_activity_color()),
            tab_bar_style: TabBarStyle {
                background: config.tab_bar_background.map(rgb),
                border: config.tab_bar_border.map(rgb),
                opacity: config.tab_bar_opacity,
                radius_pt: config.bar_radius,
                border_pt: config.bar_border_width,
                icon_radius_pt: config.sidebar_icon_radius,
                icon_border: config.sidebar_icon_border.map(rgb),
            },
            panes: PaneStyle {
                border: config.pane_border,
                color: config.pane_border_color.map(rgb),
                inactive: config.pane_border_inactive_color.map(rgb),
                width_pt: config.pane_border_width,
                radius_pt: config.pane_border_radius,
                gap_pt: config.pane_gap,
            },
            tab_min_width: config.tab_min_width as usize,
            sidebar_animation: config.sidebar_animation,
            sidebar_visible: config.sidebar_visible,
            working_directory: config.working_directory.clone(),
            save_state: config.save_state,
            log_level: config.log_level.clone(),
            quit_after_last_window_closed: config.quit_after_last_window_closed,
            shell_integration: config.shell_integration,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Settings {
        let (config, warnings) = bamboo_config::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        Settings::from_config(&config)
    }

    #[test]
    fn the_default_configuration_looks_like_the_application_did_before() {
        let settings = settings("");
        assert_eq!(settings.font_size_pt, 14.0);
        assert_eq!(settings.padding_pt, (8.0, 6.0));
        assert_eq!(settings.background, Rgb::from_hex(0x1a1b26));
        assert_eq!(settings.foreground, Rgb::from_hex(0xc0caf5));
        assert_eq!(settings.cursor, Rgb::from_hex(0xc0caf5));
        assert_eq!(settings.cursor_style, CursorStyle::DEFAULT);
    }

    #[test]
    fn the_colors_and_the_padding_come_from_the_file() {
        let settings = settings(
            "font-size = 9\nbackground = #000001\nforeground = #000002\ncursor-color = #000003\n\
             window-padding-x = 20\nwindow-padding-y = 0\n",
        );
        assert_eq!(settings.font_size_pt, 9.0);
        assert_eq!(settings.background, Rgb::from_hex(1));
        assert_eq!(settings.foreground, Rgb::from_hex(2));
        assert_eq!(settings.cursor, Rgb::from_hex(3));
        assert_eq!(settings.padding_pt, (20.0, 0.0));
    }

    #[test]
    fn without_a_cursor_color_the_cursor_follows_the_foreground() {
        let settings = settings("foreground = #102030\n");
        assert_eq!(settings.cursor, Rgb::from_hex(0x102030));
    }

    #[test]
    fn the_cursor_style_comes_from_the_file() {
        for (text, shape, blinking) in [
            ("cursor-style = bar\n", TermCursorShape::Bar, true),
            (
                "cursor-style = underline\ncursor-blink = false\n",
                TermCursorShape::Underline,
                false,
            ),
            ("cursor-blink = false\n", TermCursorShape::Block, false),
        ] {
            let style = settings(text).cursor_style;
            assert_eq!((style.shape, style.blinking), (shape, blinking), "{text}");
        }
    }

    #[test]
    fn the_palette_entries_reach_the_table_of_the_renderer() {
        let default = settings("");
        let custom = settings("palette = 1=#010203\npalette = 255=#040506\n");
        assert_ne!(default.palette, custom.palette);
        let again = settings("palette = 1=#010203\npalette = 255=#040506\n");
        assert_eq!(custom.palette, again.palette);
    }

    // --- the blink style (H4.6) ---

    #[test]
    fn the_blink_style_comes_from_the_file() {
        assert_eq!(settings("").blink_style, BlinkStyle::Blink);
        assert_eq!(
            settings("cursor-blink-style = expand\n").blink_style,
            BlinkStyle::Expand
        );
        assert_eq!(
            settings("cursor-blink-style = blink\n").blink_style,
            BlinkStyle::Blink
        );
    }

    #[test]
    fn the_blink_style_does_not_touch_the_cursor_style_of_a_program() {
        // The style is only the application's: DECSCUSR changes the shape and whether it
        // blinks, and `cursor_style` is what the terminal starts with.
        let plain = settings("");
        let expand = settings("cursor-blink-style = expand\n");
        assert_eq!(plain.cursor_style, expand.cursor_style);
        let changes = plain.diff(&expand);
        assert!(changes.blink_style && !changes.cursor_style);
    }

    // --- font metrics (H5.5) ---

    #[test]
    fn the_line_height_and_the_letter_spacing_come_from_the_file() {
        let default = settings("");
        assert_eq!((default.line_height, default.letter_spacing_pt), (1.0, 0.0));
        let custom = settings("line-height = 1.3\nletter-spacing = -0.5\n");
        assert_eq!((custom.line_height, custom.letter_spacing_pt), (1.3, -0.5));
    }

    #[test]
    fn the_metrics_are_reported_apart_from_the_size_and_the_rest() {
        let base = settings("");
        for text in ["line-height = 1.5\n", "letter-spacing = 2\n"] {
            assert_eq!(
                base.diff(&settings(text)),
                Changes {
                    font_metrics: true,
                    ..Changes::default()
                },
                "{text}"
            );
        }
        let size = base.diff(&settings("font-size = 20\n"));
        assert!(size.font_size && !size.font_metrics);
        assert!(
            base.diff(&settings("line-height = 1\nletter-spacing = 0\n"))
                .is_empty()
        );
    }

    #[test]
    fn the_weights_come_from_the_file_and_are_reported_apart() {
        let default = settings("");
        assert_eq!(default.font_weights, Weights::DEFAULT);
        let custom = settings("font-weight = light\nfont-weight-bold = 600\n");
        assert_eq!(
            custom.font_weights,
            Weights {
                normal: 300,
                bold: 600
            }
        );
        assert_eq!(
            default.diff(&custom),
            Changes {
                font_weight: true,
                ..Changes::default()
            }
        );
    }

    // --- scrollback (H6.1) ---

    #[test]
    fn the_scrollback_comes_from_the_file_and_is_reported_apart() {
        let default = settings("");
        assert_eq!(default.scrollback_lines, 10_000);
        let custom = settings("scrollback-lines = 500\n");
        assert_eq!(custom.scrollback_lines, 500);
        assert_eq!(
            default.diff(&custom),
            Changes {
                scrollback: true,
                ..Changes::default()
            }
        );
        assert!(
            default
                .diff(&settings("scrollback-lines = 10000\n"))
                .is_empty()
        );
    }

    #[test]
    fn the_scrollback_limit_comes_from_the_file_and_is_reported_with_the_lines() {
        let default = settings("");
        assert_eq!(default.scrollback_limit, 10 << 20);
        let custom = settings("scrollback-limit = 2MB\n");
        assert_eq!(custom.scrollback_limit, 2 << 20);
        assert_eq!(
            default.diff(&custom),
            Changes {
                scrollback: true,
                ..Changes::default()
            }
        );
        assert!(
            default
                .diff(&settings("scrollback-limit = 10MB\n"))
                .is_empty()
        );
    }

    // --- selection and paste (H6.2) ---

    #[test]
    fn the_selection_color_and_the_paste_warning_come_from_the_file() {
        let default = settings("");
        assert_eq!(default.paste_warn_lines, 2);
        // The foreground 0xc0caf5 at 30 % over the background 0x1a1b26.
        assert_eq!(default.selection, Rgb::from_hex(0x4c5064));
        let custom = settings("selection-background = #112233\npaste-warn-lines = 0\n");
        assert_eq!(custom.selection, Rgb::from_hex(0x112233));
        assert_eq!(custom.paste_warn_lines, 0);
        assert_eq!(
            default.diff(&custom),
            Changes {
                colors: true,
                paste_warn: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_default_selection_follows_the_text_and_background_colors() {
        let changes = settings("").diff(&settings("background = #000000\n"));
        assert!(changes.colors);
        assert!(!changes.paste_warn);
    }

    // --- ligatures (H5.1) ---

    fn tags(settings: &Settings) -> Vec<String> {
        settings
            .font_features
            .iter()
            .map(|f| {
                format!(
                    "{}{}",
                    if f.enabled { "" } else { "-" },
                    String::from_utf8_lossy(&f.tag)
                )
            })
            .collect()
    }

    #[test]
    fn the_font_family_and_features_come_from_the_file() {
        let default = settings("");
        assert!(default.font_family.is_empty());
        assert_eq!(tags(&default), ["calt", "liga"]);
        let custom = settings(
            "font-family = Fira Code\nfont-family = Symbols\nfont-features = -liga, -calt\n",
        );
        assert_eq!(custom.font_family, ["Fira Code", "Symbols"]);
        assert_eq!(tags(&custom), ["-liga", "-calt"]);
    }

    #[test]
    fn the_features_and_the_family_are_reported_apart() {
        let base = settings("");
        let features = base.diff(&settings("font-features = -liga\n"));
        assert_eq!(
            features,
            Changes {
                font_features: true,
                ..Changes::default()
            }
        );
        let family = base.diff(&settings("font-family = Fira Code\n"));
        assert_eq!(
            family,
            Changes {
                font_family: true,
                ..Changes::default()
            }
        );
        // A fallback family changes the font, and so does their order.
        let first = settings("font-family = A\n");
        let both = settings("font-family = A\nfont-family = B\n");
        assert!(first.diff(&both).font_family);
        assert!(
            both.diff(&settings("font-family = B\nfont-family = A\n"))
                .font_family
        );
        assert!(both.diff(&both.clone()).is_empty());
    }

    fn names(families: &[&str]) -> Vec<String> {
        families.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn the_title_names_every_missing_family() {
        assert_eq!(window_title_with_fonts(&[], &[], None), "Bamboo");
        assert_eq!(
            window_title_with_fonts(&[], &names(&["asdasd"]), None),
            "Bamboo: font family not found: asdasd"
        );
        assert_eq!(
            window_title_with_fonts(&[], &names(&["asdasd", "Symbols Nerd Font"]), None),
            "Bamboo: fonts not found: asdasd, Symbols Nerd Font"
        );
    }

    #[test]
    fn only_the_families_before_the_main_font_are_told_about() {
        let all = names(&["Fantasque", "Symbols"]);
        assert!(missing_before_main(&all, &names(&["Symbols"])).is_empty());
        assert_eq!(
            missing_before_main(&all, &names(&["Fantasque"])),
            ["Fantasque"]
        );
        assert_eq!(
            missing_before_main(&all, &names(&["Fantasque", "Symbols"])),
            ["Fantasque", "Symbols"]
        );
        assert!(missing_before_main(&all, &[]).is_empty());
        assert!(missing_before_main(&[], &[]).is_empty());
    }

    #[test]
    fn missing_families_are_not_counted_as_configuration_errors() {
        let title = window_title_with_fonts(&[], &names(&["A", "B", "C"]), None);
        assert!(!title.contains("configuration error"), "{title}");
        assert!(!title.contains("validate-config"), "{title}");
    }

    #[test]
    fn the_title_keeps_the_configuration_errors_and_adds_the_families() {
        let broken = warnings("font-sze = 12\n");
        let only_config = window_title_with_fonts(&broken, &[], None);
        assert_eq!(only_config, window_title(&broken, None));
        let both = window_title_with_fonts(&broken, &names(&["Nope"]), None);
        assert_eq!(both, format!("{only_config}; font family not found: Nope"));
    }

    #[test]
    fn the_ligatures_at_the_cursor_come_from_the_file() {
        assert!(!settings("").break_ligatures_at_cursor);
        assert!(!settings("font-ligatures-cursor = keep\n").break_ligatures_at_cursor);
        let broken = settings("font-ligatures-cursor = break\n");
        assert!(broken.break_ligatures_at_cursor);
        let changes = settings("").diff(&broken);
        assert_eq!(
            changes,
            Changes {
                ligatures_cursor: true,
                ..Changes::default()
            }
        );
    }

    // --- transparency (H4.5) ---

    #[test]
    fn the_transparency_comes_from_the_file() {
        let default = settings("");
        assert_eq!((default.opacity, default.blur), (1.0, 0));
        let custom = settings("background-opacity = 0.8\nbackground-blur = true\n");
        assert_eq!((custom.opacity, custom.blur), (0.8, 20));
        assert_eq!(settings("background-blur = 45\n").blur, 45);
    }

    #[test]
    fn the_window_is_transparent_only_below_an_opacity_of_one() {
        assert!(!settings("").transparent());
        assert!(!settings("background-opacity = 1\nbackground-blur = 30\n").transparent());
        assert!(settings("background-opacity = 0.99\n").transparent());
        assert!(settings("background-opacity = 0\n").transparent());
    }

    #[test]
    fn the_opacity_is_not_part_of_the_background_color() {
        // OSC 11 answers with the color the terminal is given: a program decides if the
        // background is light or dark from it, whatever the opacity.
        let opaque = settings("background = #123456\n");
        let clear = settings("background = #123456\nbackground-opacity = 0.3\n");
        assert_eq!(opaque.background, clear.background);
        assert!(!opaque.diff(&clear).colors);
    }

    // --- what a reload has to apply (H4.2: R4, R6) ---

    #[test]
    fn two_equal_configurations_change_nothing() {
        let text = "font-size = 12\nbackground = #101010\npalette = 3=#ffffff\n";
        assert!(settings(text).diff(&settings(text)).is_empty());
        assert!(settings("").diff(&settings("# nothing\n")).is_empty());
    }

    #[test]
    fn each_key_marks_only_its_own_change() {
        let base = settings("");
        let cases = [
            (
                "font-size = 20\n",
                Changes {
                    font_size: true,
                    ..Changes::default()
                },
            ),
            (
                "window-padding-x = 1\n",
                Changes {
                    padding: true,
                    ..Changes::default()
                },
            ),
            (
                "window-padding-y = 1\n",
                Changes {
                    padding: true,
                    ..Changes::default()
                },
            ),
            (
                "background = #000000\n",
                Changes {
                    colors: true,
                    ..Changes::default()
                },
            ),
            (
                "foreground = #000000\n",
                Changes {
                    colors: true,
                    ..Changes::default()
                },
            ),
            (
                "cursor-color = #123456\n",
                Changes {
                    colors: true,
                    ..Changes::default()
                },
            ),
            (
                "palette = 9=#123456\n",
                Changes {
                    colors: true,
                    ..Changes::default()
                },
            ),
            (
                "cursor-style = bar\n",
                Changes {
                    cursor_style: true,
                    ..Changes::default()
                },
            ),
            (
                "cursor-blink = false\n",
                Changes {
                    cursor_style: true,
                    ..Changes::default()
                },
            ),
            (
                "cursor-blink-style = expand\n",
                Changes {
                    blink_style: true,
                    ..Changes::default()
                },
            ),
            (
                "background-opacity = 0.8\n",
                Changes {
                    opacity: true,
                    ..Changes::default()
                },
            ),
            (
                "background-blur = 30\n",
                Changes {
                    blur: true,
                    ..Changes::default()
                },
            ),
            (
                "background-blur = true\n",
                Changes {
                    blur: true,
                    ..Changes::default()
                },
            ),
            (
                "bar-font-family = Inter\n",
                Changes {
                    bar_font_family: true,
                    ..Changes::default()
                },
            ),
            (
                "sidebar-visible = false\n",
                Changes {
                    sidebar_visible: true,
                    ..Changes::default()
                },
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(base.diff(&settings(text)), expected, "{text}");
        }
    }

    #[test]
    fn a_change_in_the_borders_of_the_panes_is_reported() {
        let changes = settings("").diff(&settings("pane-gap = 10\n"));
        assert_eq!(
            changes,
            Changes {
                panes: true,
                ..Changes::default()
            }
        );
        let style = settings("pane-border = false\npane-border-width = 2\n").panes;
        assert!(!style.border);
        assert_eq!(style.width_pt, 2.0);
    }

    #[test]
    fn several_changes_are_all_reported() {
        let changes = settings("").diff(&settings(
            "font-size = 20\nwindow-padding-x = 1\nbackground = #000000\ncursor-style = bar\n\
             cursor-blink-style = expand\nbackground-opacity = 0.5\nbackground-blur = 10\n",
        ));
        assert_eq!(
            changes,
            Changes {
                colors: true,
                padding: true,
                font_size: true,
                font_metrics: false,
                font_weight: false,
                font_family: false,
                bar_font_family: false,
                font_features: false,
                ligatures_cursor: false,
                scrollback: false,
                paste_warn: false,
                keybinds: false,
                sequence_timeout: false,
                notice_duration: false,
                tab_title: false,
                tab_min_width: false,
                sidebar_animation: false,
                sidebar_visible: false,
                cursor_style: true,
                blink_style: true,
                opacity: true,
                blur: true,
                panes: false,
            }
        );
        assert!(!changes.is_empty());
    }

    #[test]
    fn a_key_that_goes_away_brings_the_default_back() {
        let customized = settings("font-size = 20\nbackground = #000000\n");
        let changes = customized.diff(&settings(""));
        assert!(changes.font_size && changes.colors);
        assert!(!changes.padding && !changes.cursor_style);
    }

    #[test]
    fn the_cursor_color_follows_the_foreground_in_the_diff() {
        // No `cursor-color`: changing the text color moves the cursor with it.
        let changes = settings("").diff(&settings("foreground = #010203\n"));
        assert!(changes.colors);
    }

    #[test]
    fn a_line_with_a_mistake_does_not_change_the_rest_of_the_settings() {
        let changes = settings("").diff(&Settings::from_config(
            &bamboo_config::parse("font-size = nope\nbackground = #000000\n").0,
        ));
        assert_eq!(
            changes,
            Changes {
                colors: true,
                ..Changes::default()
            }
        );
    }

    // --- the title of the window (H4.3: R8) ---

    fn warnings(text: &str) -> Vec<Warning> {
        bamboo_config::parse(text).1
    }

    fn window_title_of(warnings: &[Warning]) -> String {
        window_title(warnings, None)
    }

    #[test]
    fn without_mistakes_the_title_is_just_the_name() {
        assert_eq!(window_title_of(&warnings("font-size = 12\n")), "Bamboo");
        assert_eq!(window_title(&[], None), "Bamboo");
    }

    #[test]
    fn one_mistake_is_shown_with_its_line_and_message() {
        assert_eq!(
            window_title_of(&warnings("\nfont-sze = 12\n")),
            "Bamboo: configuration error, line 2: unknown key `font-sze`; did you mean `font-size`?"
        );
    }

    #[test]
    fn a_mistake_about_the_whole_file_has_no_line() {
        let warning = Warning {
            file: Some("/x/bamboo.conf".into()),
            line: None,
            message: "cannot read the file: permission denied".to_string(),
        };
        assert_eq!(
            window_title(&[warning], None),
            "Bamboo: configuration error: cannot read the file: permission denied"
        );
    }

    #[test]
    fn several_mistakes_are_counted_and_point_to_the_command() {
        assert_eq!(
            window_title_of(&warnings("font-sze = 1\nbogus\nfont-size = big\n")),
            "Bamboo: 3 configuration errors (run bamboo +validate-config)"
        );
        assert_eq!(
            window_title_of(&warnings("bogus\nbogus\n")),
            "Bamboo: 2 configuration errors (run bamboo +validate-config)"
        );
    }

    #[test]
    fn the_title_goes_back_to_the_name_when_the_mistakes_are_fixed() {
        let broken = window_title_of(&warnings("font-sze = 12\n"));
        let fixed = window_title_of(&warnings("font-size = 12\n"));
        assert_ne!(broken, fixed);
        assert_eq!(fixed, "Bamboo");
    }

    #[test]
    fn a_mistake_does_not_stop_the_rest_from_being_applied() {
        let (config, warnings) = bamboo_config::parse("font-size = big\nbackground = #000001\n");
        assert_eq!(warnings.len(), 1);
        let settings = Settings::from_config(&config);
        assert_eq!(settings.background, Rgb::from_hex(1));
        assert_eq!(
            settings.font_size_pt, 14.0,
            "the key with the mistake keeps its default"
        );
    }

    #[test]
    fn a_mistake_in_an_included_file_names_the_file() {
        let main = Path::new("/cfg/bamboo.conf");
        let in_theme = Warning {
            file: Some("/cfg/themes/mine.conf".into()),
            line: Some(2),
            message: "unknown key `x`".to_string(),
        };
        assert_eq!(
            window_title(std::slice::from_ref(&in_theme), Some(main)),
            "Bamboo: configuration error, mine.conf:2: unknown key `x`"
        );
        let in_main = Warning {
            file: Some(main.into()),
            ..in_theme
        };
        assert_eq!(
            window_title(&[in_main], Some(main)),
            "Bamboo: configuration error, line 2: unknown key `x`"
        );
    }

    #[test]
    fn several_mistakes_are_still_only_counted_even_from_other_files() {
        let warning = |file: &str| Warning {
            file: Some(file.into()),
            line: Some(1),
            message: "x".to_string(),
        };
        assert_eq!(
            window_title(
                &[warning("/cfg/bamboo.conf"), warning("/cfg/a.conf")],
                Some(Path::new("/cfg/bamboo.conf"))
            ),
            "Bamboo: 2 configuration errors (run bamboo +validate-config)"
        );
    }

    // --- the font size keybindings (H7.1: R10) ---

    #[test]
    fn the_font_size_steps_by_a_point_between_the_limits() {
        assert_eq!(stepped_font_size(14.0, 1), 15.0);
        assert_eq!(stepped_font_size(14.0, -1), 13.0);
        assert_eq!(stepped_font_size(MAX_FONT_SIZE_PT, 1), MAX_FONT_SIZE_PT);
        assert_eq!(stepped_font_size(MIN_FONT_SIZE_PT, -1), MIN_FONT_SIZE_PT);
        assert_eq!(stepped_font_size(6.5, -1), MIN_FONT_SIZE_PT);
        // A file with a size outside the limits comes back inside with the first step.
        assert_eq!(stepped_font_size(100.0, -1), MAX_FONT_SIZE_PT);
    }

    #[test]
    fn a_reload_keeps_the_chosen_size_unless_the_file_changed_it() {
        assert_eq!(size_after_reload(14.0, 14.0, 18.0), 18.0);
        assert_eq!(size_after_reload(14.0, 20.0, 18.0), 20.0);
        assert_eq!(size_after_reload(14.0, 14.0, 14.0), 14.0);
    }

    // --- the keybindings (H7.2: R12, R13) ---

    use bamboo_input::Action;

    fn default_keybinds() -> Keybinds {
        Keybinds::defaults(Platform::current())
    }

    fn trigger(text: &str) -> bamboo_input::Trigger {
        bamboo_input::parse_trigger(text).unwrap()
    }

    #[test]
    fn without_keybind_lines_the_table_is_the_defaults() {
        assert_eq!(*settings("").keybinds, default_keybinds());
    }

    #[test]
    fn the_lines_of_keybind_change_the_table() {
        let custom =
            settings("keybind = cmd+k=unbind\nkeybind = cmd+j=copy\nkeybind = cmd+c=paste\n");
        let binds = &custom.keybinds;
        assert_eq!(binds.get(&trigger("cmd+k"), false), None);
        assert_eq!(binds.get(&trigger("cmd+j"), false), Some(&Action::Copy));
        assert_eq!(binds.get(&trigger("cmd+c"), false), Some(&Action::Paste));
        let cleared = settings("keybind = clear\n");
        assert!(cleared.keybinds.is_empty());
    }

    #[test]
    fn a_reload_marks_the_keybinds_only_when_the_table_changes() {
        let base = settings("");
        // Repeating a default changes nothing.
        let same = settings("keybind = cmd+c=copy\n");
        assert!(!base.diff(&same).keybinds);
        assert!(base.diff(&same).is_empty());
        let changed = settings("keybind = cmd+k=unbind\n");
        let changes = base.diff(&changed);
        assert!(changes.keybinds);
        assert_eq!(
            changes,
            Changes {
                keybinds: true,
                ..Changes::default()
            }
        );
        // And back: taking the line out brings the default again.
        assert!(changed.diff(&base).keybinds);
    }

    #[test]
    fn a_bad_line_keeps_the_rest_of_the_table() {
        let (config, warnings) =
            bamboo_config::parse("keybind = cmd+j=nonsense\nkeybind = cmd+l=paste\n");
        assert_eq!(warnings.len(), 1);
        let settings = Settings::from_config(&config);
        assert_eq!(
            settings.keybinds.get(&trigger("cmd+c"), false),
            Some(&Action::Copy)
        );
        assert_eq!(settings.keybinds.get(&trigger("cmd+j"), false), None);
        assert_eq!(
            settings.keybinds.get(&trigger("cmd+l"), false),
            Some(&Action::Paste)
        );
    }

    // --- sequences of shortcuts (H7.3) ---

    #[test]
    fn the_sequence_timeout_comes_from_the_file() {
        assert_eq!(
            settings("").sequence_timeout,
            Some(Duration::from_millis(1000))
        );
        assert_eq!(
            settings("keybind-sequence-timeout = 2s\n").sequence_timeout,
            Some(Duration::from_secs(2))
        );
        assert_eq!(
            settings("keybind-sequence-timeout = 0\n").sequence_timeout,
            None
        );
    }

    #[test]
    fn a_new_timeout_or_a_new_sequence_is_a_change() {
        let base = settings("");
        let changes = base.diff(&settings("keybind-sequence-timeout = 3s\n"));
        assert_eq!(
            changes,
            Changes {
                sequence_timeout: true,
                ..Changes::default()
            }
        );
        let changes = base.diff(&settings("keybind = ctrl+a>c=copy\n"));
        assert_eq!(
            changes,
            Changes {
                keybinds: true,
                ..Changes::default()
            }
        );
        assert!(
            base.diff(&settings("keybind-sequence-timeout = 1000ms\n"))
                .is_empty()
        );
    }

    // --- notices (H7.8: R13) ---

    #[test]
    fn the_tab_min_width_comes_from_the_file_and_is_a_change() {
        assert_eq!(settings("").tab_min_width, 12);
        let wide = settings("tab-min-width = 20\n");
        assert_eq!(wide.tab_min_width, 20);
        assert_eq!(
            settings("").diff(&wide),
            Changes {
                tab_min_width: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_sidebar_animation_comes_from_the_file_and_is_a_change() {
        assert_eq!(settings("").sidebar_animation, Duration::from_millis(150));
        let slow = settings("sidebar-animation = 400ms\n");
        assert_eq!(slow.sidebar_animation, Duration::from_millis(400));
        assert_eq!(
            settings("").diff(&slow),
            Changes {
                sidebar_animation: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_borders_of_the_bars_come_from_the_file_and_are_a_change_of_colors() {
        let styled = settings(
            "bar-radius = 0\nbar-border-width = 2\nsidebar-icon-radius = 8\nsidebar-icon-border = #00ff00\n",
        );
        assert_eq!(
            styled.tab_bar_style,
            TabBarStyle {
                radius_pt: 0.0,
                border_pt: 2.0,
                icon_radius_pt: 8.0,
                icon_border: Some(Rgb::from_hex(0x00ff00)),
                ..TabBarStyle::default()
            }
        );
        assert_eq!(
            settings("").diff(&styled),
            Changes {
                colors: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_style_of_the_bar_comes_from_the_file_and_is_a_change_of_colors() {
        assert_eq!(settings("").tab_bar_style, TabBarStyle::default());
        let styled = settings("tab-bar-background = #ff0000\ntab-bar-opacity = 0.5\n");
        assert_eq!(
            styled.tab_bar_style,
            TabBarStyle {
                background: Some(Rgb::from_hex(0xff0000)),
                border: None,
                opacity: Some(0.5),
                ..TabBarStyle::default()
            }
        );
        assert_eq!(
            settings("").diff(&styled),
            Changes {
                colors: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_activity_color_comes_from_the_file_and_is_a_change_of_colors() {
        assert_eq!(settings("").tab_activity, Rgb::from_hex(0x7aa2f7));
        let red = settings("tab-activity-color = #ff0000\n");
        assert_eq!(red.tab_activity, Rgb::from_hex(0xff0000));
        assert_eq!(
            settings("").diff(&red),
            Changes {
                colors: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_tab_title_format_comes_from_the_file_and_is_a_change() {
        assert_eq!(settings("").tab_title, TitleFormat::default());
        assert_eq!(
            settings("tab-title-format = {index}\n").tab_title,
            TitleFormat::parse("{index}").unwrap()
        );
        assert_eq!(
            settings("").diff(&settings("tab-title-format = {index}\n")),
            Changes {
                tab_title: true,
                ..Changes::default()
            }
        );
    }

    #[test]
    fn the_notice_duration_comes_from_the_file_and_is_a_change() {
        assert_eq!(
            settings("").notice_duration,
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            settings("notice-duration = 2s\n").notice_duration,
            Some(Duration::from_secs(2))
        );
        assert_eq!(settings("notice-duration = 0\n").notice_duration, None);
        assert_eq!(
            settings("").diff(&settings("notice-duration = 1s\n")),
            Changes {
                notice_duration: true,
                ..Changes::default()
            }
        );
        assert!(
            settings("")
                .diff(&settings("notice-duration = 500\n"))
                .is_empty()
        );
    }
}
