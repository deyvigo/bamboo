//! The table of keys: one place says what each key accepts, its default and its
//! description, and the parser, the template and `+show-config` all read it.

use crate::config::default_features;
use crate::config::default_palette;
use std::time::Duration;

use bamboo_input::parse_keybind;

use crate::{
    BlinkStyle, Color, Config, CursorShape, Feature, LigaturesCursor, SaveState, ShellIntegration,
    WorkingDirectory,
};

/// Whether a change to the key reaches a running Bamboo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reload {
    /// Applied when the file is saved.
    Live,
    /// Read at startup only: a change needs a restart.
    #[allow(dead_code)] // No key needs it yet; the first one that does uses it.
    Restart,
}

/// A value the key does not accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Invalid;

pub(crate) struct Key {
    pub name: &'static str,
    pub description: &'static str,
    pub reload: Reload,
    /// The loader handles the key (it needs the file system), not `apply`.
    pub file_level: bool,
    /// What the key accepts, for the template.
    pub values: &'static str,
    /// The line of the template: the default, or a commented example when there is none.
    pub template: &'static str,
    /// Sets the key from the text after the `=`. The caller words the error from `name`,
    /// `values` and the text, so the message cannot differ from the template.
    pub apply: fn(&mut Config, &str) -> Result<(), Invalid>,
    /// Puts the key back to its default (`key =` with no value).
    pub reset: fn(&mut Config),
    /// The lines `key = value` that give the value in `config` again.
    pub show: fn(&Config) -> Vec<String>,
}

/// Keys of `configuracion.md` that Bamboo does not apply yet. They are accepted and ignored
/// without a warning, so a file copied from the documentation does not fill the log.
/// Whether `value` is a log filter as `BAMBOO_LOG` takes it: directives separated by
/// commas, each a level or `target=level`, where a target is a Rust path.
pub fn valid_log_filter(value: &str) -> bool {
    const LEVELS: [&str; 6] = ["trace", "debug", "info", "warn", "error", "off"];
    let level = |text: &str| LEVELS.contains(&text.to_ascii_lowercase().as_str());
    let target = |text: &str| {
        !text.is_empty()
            && text.split("::").all(|part| {
                !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
    };
    !value.is_empty()
        && value
            .split(',')
            .all(|directive| match directive.trim().split_once('=') {
                Some((name, value)) => target(name.trim()) && level(value.trim()),
                None => level(directive.trim()),
            })
}

pub(crate) const PENDING: &[&str] = &[
    "tab-bar-height",
    "tab-show-close-button",
    "sidebar-position",
    "sidebar-width",
    "sidebar-animation",
    "sidebar-show-cwd",
    "shell",
    "shell-args",
    "macos-option-as-alt",
];

/// The distance of edition between two names: how many characters have to be inserted,
/// removed or changed to get from one to the other.
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(x != *y))
                .min(row[j] + 1)
                .min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The one of `candidates` that `name` was probably meant to be: the closest, if it is
/// at most two edits away and the name is not so short that anything would match.
pub(crate) fn suggest_among<'a>(
    name: &str,
    candidates: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    candidates
        .map(|candidate| (distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= 2 && *distance * 2 < name.len())
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

/// The key `name` was probably meant to be. Keys that are documented but not applied yet
/// are not proposed.
pub(crate) fn suggest(name: &str) -> Option<&'static str> {
    suggest_among(name, KEYS.iter().map(|key| key.name))
}

pub(crate) fn find(name: &str) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.name == name)
}

fn integer(text: &str, max: u32) -> Result<u32, Invalid> {
    text.parse()
        .ok()
        .filter(|value| *value <= max)
        .ok_or(Invalid)
}

fn boolean(text: &str) -> Result<bool, Invalid> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(Invalid),
    }
}

/// The weight names, from the CSS scale.
const WEIGHTS: [(&str, u16); 9] = [
    ("thin", 100),
    ("extralight", 200),
    ("light", 300),
    ("regular", 400),
    ("medium", 500),
    ("semibold", 600),
    ("bold", 700),
    ("extrabold", 800),
    ("black", 900),
];

/// A weight: a name of [`WEIGHTS`] or a whole number from 1 to 1000.
fn weight(text: &str) -> Result<u16, Invalid> {
    if let Some((_, value)) = WEIGHTS.iter().find(|(name, _)| *name == text) {
        return Ok(*value);
    }
    text.parse()
        .ok()
        .filter(|value| (1..=1000).contains(value))
        .ok_or(Invalid)
}

/// The text that [`weight`] reads back: the name if the value has one.
fn weight_text(value: u16) -> String {
    WEIGHTS
        .iter()
        .find(|(_, weight)| *weight == value)
        .map_or_else(|| value.to_string(), |(name, _)| (*name).to_string())
}

/// A finite number inside `range`.
fn number(text: &str, range: std::ops::RangeInclusive<f32>) -> Result<f32, Invalid> {
    text.parse()
        .ok()
        .filter(|value: &f32| value.is_finite() && range.contains(value))
        .ok_or(Invalid)
}

/// The units of a size and their weight in bytes, the largest first.
const SIZE_UNITS: [(&str, u64); 4] = [("GB", 1 << 30), ("MB", 1 << 20), ("KB", 1 << 10), ("B", 1)];

/// The most bytes of history `scrollback-limit` takes: 4 GB.
const SCROLLBACK_LIMIT_MAX: u64 = 4 << 30;

/// A size in bytes: whole digits and an optional unit (`B`, `KB`, `MB` or `GB`, in any
/// case; bytes without one), 1 KB being 1024 bytes, up to `max`.
fn size(text: &str, max: u64) -> Result<u64, Invalid> {
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits);
    let unit = unit.trim_start();
    let factor = if unit.is_empty() {
        1
    } else {
        SIZE_UNITS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(unit))
            .map(|(_, factor)| *factor)
            .ok_or(Invalid)?
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|number| number.checked_mul(factor))
        .filter(|bytes| *bytes <= max)
        .ok_or(Invalid)
}

/// The text that [`size`] reads back: the largest unit that gives the value exactly.
fn size_text(bytes: u64) -> String {
    if bytes == 0 {
        return "0".to_string();
    }
    let (name, factor) = SIZE_UNITS
        .iter()
        .find(|(_, factor)| bytes.is_multiple_of(*factor))
        .copied()
        .unwrap_or(("B", 1));
    format!("{}{name}", bytes / factor)
}

/// A duration: whole digits and an optional unit, `ms` or `s` in any case (milliseconds
/// without one), up to `max_ms`.
fn duration(text: &str, max_ms: u64) -> Result<Duration, Invalid> {
    let digits = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits);
    let factor = match unit.trim_start().to_ascii_lowercase().as_str() {
        "" | "ms" => 1,
        "s" => 1000,
        _ => return Err(Invalid),
    };
    number
        .parse::<u64>()
        .ok()
        .and_then(|number| number.checked_mul(factor))
        .filter(|ms| *ms <= max_ms)
        .map(Duration::from_millis)
        .ok_or(Invalid)
}

/// The text that [`duration`] reads back: seconds when they are exact, milliseconds
/// otherwise.
fn duration_text(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms != 0 && ms.is_multiple_of(1000) {
        format!("{}s", ms / 1000)
    } else if ms == 0 {
        "0".to_string()
    } else {
        format!("{ms}ms")
    }
}

/// The longest wait between the steps of a sequence of shortcuts.
const SEQUENCE_TIMEOUT_MAX_MS: u64 = 60_000;
/// The longest the sidebar takes to fold or unfold, in milliseconds.
const SIDEBAR_ANIMATION_MAX_MS: u64 = 2_000;

/// The longest a brief notice stays: longer, it would hide the prompt for too long.
const NOTICE_DURATION_MAX_MS: u64 = 10_000;

/// The most rows of history `scrollback-lines` takes.
const SCROLLBACK_MAX: u32 = 1_000_000;

/// The intensity `background-blur = true` stands for, the one Ghostty uses.
const BLUR_TRUE: u32 = 20;

/// The highest `background-blur` intensity.
const BLUR_MAX: u32 = 100;

fn color(text: &str) -> Result<Color, Invalid> {
    Color::parse(text).map_err(|_| Invalid)
}

pub(crate) static KEYS: &[Key] = &[
    Key {
        name: "font-family",
        description: "The font family. The first one is the main font; the others are read but not used yet.",
        reload: Reload::Live,
        file_level: false,
        values: "a family name",
        template: "# font-family = JetBrains Mono",
        apply: |config, value| {
            config.font_family.push(value.to_string());
            Ok(())
        },
        reset: |config| config.font_family.clear(),
        show: |config| config.font_family.clone(),
    },
    Key {
        name: "font-features",
        description: "The OpenType features of the font, separated by commas. A `-` turns one off: `-liga, -calt` turns ligatures off.",
        reload: Reload::Live,
        file_level: false,
        values: "a list of four-letter feature tags, each with an optional + or -",
        template: "font-features = calt, liga",
        apply: |config, value| {
            let features = value
                .split(',')
                .map(|tag| Feature::parse(tag.trim()))
                .collect::<Option<Vec<_>>>()
                .ok_or(Invalid)?;
            config.font_features = features;
            Ok(())
        },
        reset: |config| config.font_features = default_features(),
        show: |config| {
            vec![
                config
                    .font_features
                    .iter()
                    .map(|feature| feature.text())
                    .collect::<Vec<_>>()
                    .join(", "),
            ]
        },
    },
    Key {
        name: "font-ligatures-cursor",
        description: "What a ligature does when the cursor is over it: `keep` leaves it whole and `break` draws its characters apart, to edit them.",
        reload: Reload::Live,
        file_level: false,
        values: "break or keep",
        template: "font-ligatures-cursor = keep",
        apply: |config, value| {
            config.font_ligatures_cursor = match value {
                "break" => LigaturesCursor::Break,
                "keep" => LigaturesCursor::Keep,
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.font_ligatures_cursor = LigaturesCursor::default(),
        show: |config| {
            vec![
                match config.font_ligatures_cursor {
                    LigaturesCursor::Keep => "keep",
                    LigaturesCursor::Break => "break",
                }
                .to_string(),
            ]
        },
    },
    Key {
        name: "font-size",
        description: "The font size in points.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 4 to 128",
        template: "font-size = 14",
        apply: |config, value| {
            let size: f32 = value.parse().map_err(|_| Invalid)?;
            if !size.is_finite() || !(4.0..=128.0).contains(&size) {
                return Err(Invalid);
            }
            config.font_size = size;
            Ok(())
        },
        reset: |config| config.font_size = Config::default().font_size,
        show: |config| vec![config.font_size.to_string()],
    },
    Key {
        name: "font-weight",
        description: "The weight of normal text: a name (thin, extralight, light, regular, medium, semibold, bold, extrabold, black) or a number. A variable font is drawn at that weight; another font uses the face of the family closest to it.",
        reload: Reload::Live,
        file_level: false,
        values: "a weight name or a whole number from 1 to 1000",
        template: "font-weight = regular",
        apply: |config, value| {
            config.font_weight = weight(value)?;
            Ok(())
        },
        reset: |config| config.font_weight = Config::default().font_weight,
        show: |config| vec![weight_text(config.font_weight)],
    },
    Key {
        name: "font-weight-bold",
        description: "The weight of bold text, with the same values as font-weight.",
        reload: Reload::Live,
        file_level: false,
        values: "a weight name or a whole number from 1 to 1000",
        template: "font-weight-bold = bold",
        apply: |config, value| {
            config.font_weight_bold = weight(value)?;
            Ok(())
        },
        reset: |config| config.font_weight_bold = Config::default().font_weight_bold,
        show: |config| vec![weight_text(config.font_weight_bold)],
    },
    Key {
        name: "line-height",
        description: "Multiplies the height of a line: 1 is the height of the font, 1.2 leaves more room between lines. The extra space is split above and below the text.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0.5 to 3",
        template: "line-height = 1",
        apply: |config, value| {
            config.line_height = number(value, 0.5..=3.0)?;
            Ok(())
        },
        reset: |config| config.line_height = Config::default().line_height,
        show: |config| vec![config.line_height.to_string()],
    },
    Key {
        name: "letter-spacing",
        description: "Width added to every cell, in points. It can be negative to bring the letters closer.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from -10 to 50",
        template: "letter-spacing = 0",
        apply: |config, value| {
            config.letter_spacing = number(value, -10.0..=50.0)?;
            Ok(())
        },
        reset: |config| config.letter_spacing = Config::default().letter_spacing,
        show: |config| vec![config.letter_spacing.to_string()],
    },
    Key {
        name: "scrollback-lines",
        description: "How many lines of history are kept for scrolling back. The oldest go first; 0 keeps none. Lines are only stored when something is written, so a high number costs nothing until it is used.",
        reload: Reload::Live,
        file_level: false,
        values: "a whole number from 0 to 1000000",
        template: "scrollback-lines = 10000",
        apply: |config, value| {
            config.scrollback_lines = integer(value, SCROLLBACK_MAX)?;
            Ok(())
        },
        reset: |config| config.scrollback_lines = Config::default().scrollback_lines,
        show: |config| vec![config.scrollback_lines.to_string()],
    },
    Key {
        name: "scrollback-limit",
        description: "The most memory the history may take, in bytes. The history is compressed, so it holds several times that in text. It is the lesser of this and scrollback-lines that counts; the oldest lines go first. 0 keeps none.",
        reload: Reload::Live,
        file_level: false,
        values: "a size from 0 to 4GB: digits and a unit (B, KB, MB or GB)",
        template: "scrollback-limit = 10MB",
        apply: |config, value| {
            config.scrollback_limit = size(value, SCROLLBACK_LIMIT_MAX)?;
            Ok(())
        },
        reset: |config| config.scrollback_limit = Config::default().scrollback_limit,
        show: |config| vec![size_text(config.scrollback_limit)],
    },
    Key {
        name: "paste-warn-lines",
        description: "From how many lines a paste asks for confirmation before it is sent, when the program has not asked for bracketed paste. 0 never asks.",
        reload: Reload::Live,
        file_level: false,
        values: "a whole number from 0 to 1000000",
        template: "paste-warn-lines = 2",
        apply: |config, value| {
            config.paste_warn_lines = integer(value, SCROLLBACK_MAX)?;
            Ok(())
        },
        reset: |config| config.paste_warn_lines = Config::default().paste_warn_lines,
        show: |config| vec![config.paste_warn_lines.to_string()],
    },
    Key {
        name: "theme",
        description: "The colors of a theme: dracula, gruvbox-dark, solarized-dark or tokyo-night, or the path to a file. It is the base of the file: the lines of the file win over it.",
        reload: Reload::Live,
        file_level: true,
        values: "a theme name or a path",
        template: "# theme = tokyo-night",
        apply: |_, _| Ok(()),
        reset: |_| {},
        show: |_| Vec::new(),
    },
    Key {
        name: "include",
        description: "Reads another file here, as if its lines were in this place. A relative path is from the directory of this file. Repeat it for more.",
        reload: Reload::Live,
        file_level: true,
        values: "a path to a file",
        template: "# include = colors.conf",
        apply: |_, _| Ok(()),
        reset: |_| {},
        show: |_| Vec::new(),
    },
    Key {
        name: "background",
        description: "The background color.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "background = #1a1b26",
        apply: |config, value| {
            config.background = color(value)?;
            Ok(())
        },
        reset: |config| config.background = Config::default().background,
        show: |config| vec![config.background.to_string()],
    },
    Key {
        name: "foreground",
        description: "The text color.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "foreground = #c0caf5",
        apply: |config, value| {
            config.foreground = color(value)?;
            Ok(())
        },
        reset: |config| config.foreground = Config::default().foreground,
        show: |config| vec![config.foreground.to_string()],
    },
    Key {
        name: "cursor-color",
        description: "The cursor color. Without it, the cursor takes the text color.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# cursor-color = #c0caf5",
        apply: |config, value| {
            config.cursor_color = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.cursor_color = None,
        show: |config| match config.cursor_color {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "selection-background",
        description: "The background of the selected text. Without it, it is the text color at 30 % over the background.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# selection-background = #33467c",
        apply: |config, value| {
            config.selection_background = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.selection_background = None,
        show: |config| match config.selection_background {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "search-background",
        description: "The background of the matches of a search; their text takes the background color. Without it, it is color 3 of the palette.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# search-background = #e0af68",
        apply: |config, value| {
            config.search_background = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.search_background = None,
        show: |config| match config.search_background {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "search-current-background",
        description: "The background of the current match of a search.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "search-current-background = #ff9e64",
        apply: |config, value| {
            config.search_current_background = color(value)?;
            Ok(())
        },
        reset: |config| {
            config.search_current_background = Config::default().search_current_background;
        },
        show: |config| vec![config.search_current_background.to_string()],
    },
    Key {
        name: "keybind",
        description: "Binds a shortcut to an action, or unbinds it. `clear` removes every shortcut so far, the defaults too. Repeat it for more; a later line wins.",
        reload: Reload::Live,
        file_level: false,
        values: "shortcut=action, shortcut=unbind or clear",
        template: "# keybind = cmd+k=unbind\n# keybind = cmd+g=send_text:git status\\n",
        apply: |config, value| {
            // An action of a later increment is accepted and changes nothing.
            if let Some(entry) = parse_keybind(value).map_err(|_| Invalid)? {
                config.keybinds.push(entry);
            }
            Ok(())
        },
        reset: |config| config.keybinds.clear(),
        show: |config| config.keybinds.iter().map(ToString::to_string).collect(),
    },
    Key {
        name: "keybind-sequence-timeout",
        description: "How long a sequence of shortcuts (`ctrl+a>c`) waits for its next step. When it runs out, the keys already pressed go to the program. 0 waits for ever.",
        reload: Reload::Live,
        file_level: false,
        values: "a duration from 0 to 60s: digits and ms or s (milliseconds without a unit)",
        template: "keybind-sequence-timeout = 1000ms",
        apply: |config, value| {
            config.keybind_sequence_timeout = duration(value, SEQUENCE_TIMEOUT_MAX_MS)?;
            Ok(())
        },
        reset: |config| {
            config.keybind_sequence_timeout = Config::default().keybind_sequence_timeout;
        },
        show: |config| vec![duration_text(config.keybind_sequence_timeout)],
    },
    Key {
        name: "notice-duration",
        description: "How long a brief notice at the bottom right of the window (`Copied`) stays on the screen. 0 shows none; the notice of a pending sequence of shortcuts shows anyway.",
        reload: Reload::Live,
        file_level: false,
        values: "a duration from 0 to 10s: digits and ms or s (milliseconds without a unit)",
        template: "notice-duration = 500ms",
        apply: |config, value| {
            config.notice_duration = duration(value, NOTICE_DURATION_MAX_MS)?;
            Ok(())
        },
        reset: |config| config.notice_duration = Config::default().notice_duration,
        show: |config| vec![duration_text(config.notice_duration)],
    },
    Key {
        name: "bar-font-family",
        description: "The font of the tab bar and the sidebar. `system` is the font of the interface of the system (SF Pro on macOS); a family is looked up as `font-family`.",
        reload: Reload::Live,
        file_level: false,
        values: "system or a family name",
        template: "bar-font-family = system",
        apply: |config, value| {
            config.bar_font_family =
                (!value.eq_ignore_ascii_case("system")).then(|| value.to_string());
            Ok(())
        },
        reset: |config| config.bar_font_family = None,
        show: |config| {
            vec![
                config
                    .bar_font_family
                    .clone()
                    .unwrap_or_else(|| "system".to_string()),
            ]
        },
    },
    Key {
        name: "tab-min-width",
        description: "The narrowest a tab gets, in cells. With more tabs than fit, the bar shows arrows and scrolls.",
        reload: Reload::Live,
        file_level: false,
        values: "a whole number from 4 to 24",
        template: "tab-min-width = 12",
        apply: |config, value| {
            let width = integer(value, bamboo_ui::TAB_MAX_WIDTH as u32)?;
            if width < bamboo_ui::TAB_MIN_WIDTH_FLOOR as u32 {
                return Err(Invalid);
            }
            config.tab_min_width = width;
            Ok(())
        },
        reset: |config| config.tab_min_width = Config::default().tab_min_width,
        show: |config| vec![config.tab_min_width.to_string()],
    },
    Key {
        name: "tab-activity-color",
        description: "The line under a tab in the background that wrote something since it was last shown. Without it, the color 4 of the palette.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# tab-activity-color = #7aa2f7",
        apply: |config, value| {
            config.tab_activity_color = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.tab_activity_color = None,
        show: |config| match config.tab_activity_color {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "tab-bar-background",
        description: "The zone of the tabs, a pill along the top of the window. Without it, a tint of the background.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# tab-bar-background = #24283b",
        apply: |config, value| {
            config.tab_bar_background = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.tab_bar_background = None,
        show: |config| match config.tab_bar_background {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "tab-bar-border",
        description: "The border of the active tab and the ring around the close button under the pointer. Without it, a tint of the text over the background.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# tab-bar-border = #565f89",
        apply: |config, value| {
            config.tab_bar_border = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.tab_bar_border = None,
        show: |config| match config.tab_bar_border {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "bar-radius",
        description: "The radius of the corners of the boxes of the bars, in points: the tabs and their zone, the + of the tabs, the New Space button, the entries of the sidebar and the search box. 0 makes them square.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 18",
        template: "bar-radius = 6",
        apply: |config, value| {
            config.bar_radius = number(value, 0.0..=18.0)?;
            Ok(())
        },
        reset: |config| config.bar_radius = Config::default().bar_radius,
        show: |config| vec![config.bar_radius.to_string()],
    },
    Key {
        name: "bar-border-width",
        description: "How thick every border of the bars is, in points: the active tab, the boxes under the pointer, the entries of the sidebar and the icons with a border. 0 draws none.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 4",
        template: "bar-border-width = 1",
        apply: |config, value| {
            config.bar_border_width = number(value, 0.0..=4.0)?;
            Ok(())
        },
        reset: |config| config.bar_border_width = Config::default().bar_border_width,
        show: |config| vec![config.bar_border_width.to_string()],
    },
    Key {
        name: "sidebar-icon-radius",
        description: "The radius of the corners of the icon with the letter of each window in the sidebar, in points; 0 makes them square.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 12",
        template: "sidebar-icon-radius = 4",
        apply: |config, value| {
            config.sidebar_icon_radius = number(value, 0.0..=12.0)?;
            Ok(())
        },
        reset: |config| config.sidebar_icon_radius = Config::default().sidebar_icon_radius,
        show: |config| vec![config.sidebar_icon_radius.to_string()],
    },
    Key {
        name: "sidebar-icon-border",
        description: "The border of the icon of each window in the sidebar, as thick as bar-border-width. Without it, the icons have no border.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# sidebar-icon-border = #565f89",
        apply: |config, value| {
            config.sidebar_icon_border = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.sidebar_icon_border = None,
        show: |config| match config.sidebar_icon_border {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "tab-bar-opacity",
        description: "How opaque the zone of the tabs is: 1 is opaque and 0 is invisible. In a translucent window, it is what the window shows through it; in an opaque one, how much of its color lies over the terminal. Without it, half as transparent as background-opacity.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 1",
        template: "# tab-bar-opacity = 0.9",
        apply: |config, value| {
            let opacity: f32 = value.parse().map_err(|_| Invalid)?;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(Invalid);
            }
            config.tab_bar_opacity = Some(opacity);
            Ok(())
        },
        reset: |config| config.tab_bar_opacity = None,
        show: |config| match config.tab_bar_opacity {
            Some(opacity) => vec![opacity.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "tab-title-format",
        description: "The title of each tab, unless the program in it sets one itself (OSC 0 or 2) and the format has no {title}. {process} is the program in the foreground, {cwd} its directory, {title} the one the program set and {index} the position of the tab.",
        reload: Reload::Live,
        file_level: false,
        values: "text with {process}, {cwd}, {title} and {index}",
        template: "tab-title-format = {process} · {cwd}",
        apply: |config, value| {
            bamboo_ui::TitleFormat::parse(value).map_err(|_| Invalid)?;
            config.tab_title_format = value.to_string();
            Ok(())
        },
        reset: |config| config.tab_title_format = Config::default().tab_title_format,
        show: |config| vec![config.tab_title_format.clone()],
    },
    Key {
        name: "sidebar-animation",
        description: "How long the sidebar takes to fold to its column of icons or unfold (toggle_sidebar). 0 does it at once.",
        reload: Reload::Live,
        file_level: false,
        values: "a duration from 0 to 2s: digits and ms or s (milliseconds without a unit)",
        template: "sidebar-animation = 150ms",
        apply: |config, value| {
            config.sidebar_animation = duration(value, SIDEBAR_ANIMATION_MAX_MS)?;
            Ok(())
        },
        reset: |config| config.sidebar_animation = Config::default().sidebar_animation,
        show: |config| vec![duration_text(config.sidebar_animation)],
    },
    Key {
        name: "sidebar-visible",
        description: "Whether the sidebar of windows is shown. Hidden, the tabs and the terminal take the whole width, peek_sidebar still shows it over the terminal while held, and toggle_sidebar does nothing.",
        reload: Reload::Live,
        file_level: false,
        values: "true or false",
        template: "sidebar-visible = true",
        apply: |config, value| {
            config.sidebar_visible = boolean(value)?;
            Ok(())
        },
        reset: |config| config.sidebar_visible = Config::default().sidebar_visible,
        show: |config| vec![config.sidebar_visible.to_string()],
    },
    Key {
        name: "palette",
        description: "Replaces one color of the 256-color palette. Repeat it for more.",
        reload: Reload::Live,
        file_level: false,
        values: "N=#rrggbb, with N from 0 to 255",
        template: "# palette = 1=#f7768e",
        apply: |config, value| {
            let (index, text) = value.split_once('=').ok_or(Invalid)?;
            let index = integer(index.trim(), 255)?;
            config.palette[index as usize] = color(text.trim())?;
            Ok(())
        },
        reset: |config| config.palette = default_palette(),
        show: |config| {
            let default = default_palette();
            (0..256)
                .filter(|&index| config.palette[index] != default[index])
                .map(|index| format!("{index}={}", config.palette[index]))
                .collect()
        },
    },
    Key {
        name: "pane-border",
        description: "Whether each pane of a tab is drawn inside a rounded border, also when it is the only one.",
        reload: Reload::Live,
        file_level: false,
        values: "true or false",
        template: "pane-border = true",
        apply: |config, value| {
            config.pane_border = boolean(value)?;
            Ok(())
        },
        reset: |config| config.pane_border = Config::default().pane_border,
        show: |config| vec![config.pane_border.to_string()],
    },
    Key {
        name: "pane-border-color",
        description: "The border of the pane with the focus. Without it, the one of the active tab (tab-bar-border).",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# pane-border-color = #565f89",
        apply: |config, value| {
            config.pane_border_color = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.pane_border_color = None,
        show: |config| {
            config
                .pane_border_color
                .iter()
                .map(ToString::to_string)
                .collect()
        },
    },
    Key {
        name: "pane-border-inactive-color",
        description: "The border of the panes without the focus. Without it, pane-border-color mixed with the background.",
        reload: Reload::Live,
        file_level: false,
        values: "#rrggbb",
        template: "# pane-border-inactive-color = #2a2e42",
        apply: |config, value| {
            config.pane_border_inactive_color = Some(color(value)?);
            Ok(())
        },
        reset: |config| config.pane_border_inactive_color = None,
        show: |config| {
            config
                .pane_border_inactive_color
                .iter()
                .map(ToString::to_string)
                .collect()
        },
    },
    Key {
        name: "pane-border-width",
        description: "How thick the border of a pane is, in points.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0.5 to 8",
        template: "pane-border-width = 1",
        apply: |config, value| {
            config.pane_border_width = number(value, 0.5..=8.0)?;
            Ok(())
        },
        reset: |config| config.pane_border_width = Config::default().pane_border_width,
        show: |config| vec![config.pane_border_width.to_string()],
    },
    Key {
        name: "pane-border-radius",
        description: "The radius of the corners of a pane, in points; 0 makes them square.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 24",
        template: "pane-border-radius = 8",
        apply: |config, value| {
            config.pane_border_radius = number(value, 0.0..=24.0)?;
            Ok(())
        },
        reset: |config| config.pane_border_radius = Config::default().pane_border_radius,
        show: |config| vec![config.pane_border_radius.to_string()],
    },
    Key {
        name: "pane-gap",
        description: "The room around each pane, in points: the same between two panes as to the edges of the terminal.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 32",
        template: "pane-gap = 4",
        apply: |config, value| {
            config.pane_gap = number(value, 0.0..=32.0)?;
            Ok(())
        },
        reset: |config| config.pane_gap = Config::default().pane_gap,
        show: |config| vec![config.pane_gap.to_string()],
    },
    Key {
        name: "window-padding-x",
        description: "The horizontal window padding, in points.",
        reload: Reload::Live,
        file_level: false,
        values: "a whole number from 0 to 256",
        template: "window-padding-x = 8",
        apply: |config, value| {
            config.padding.0 = integer(value, 256)?;
            Ok(())
        },
        reset: |config| config.padding.0 = Config::default().padding.0,
        show: |config| vec![config.padding.0.to_string()],
    },
    Key {
        name: "window-padding-y",
        description: "The vertical window padding, in points.",
        reload: Reload::Live,
        file_level: false,
        values: "a whole number from 0 to 256",
        template: "window-padding-y = 6",
        apply: |config, value| {
            config.padding.1 = integer(value, 256)?;
            Ok(())
        },
        reset: |config| config.padding.1 = Config::default().padding.1,
        show: |config| vec![config.padding.1.to_string()],
    },
    Key {
        name: "cursor-style",
        description: "The shape of the cursor at startup. A program can change it.",
        reload: Reload::Live,
        file_level: false,
        values: "block, bar or underline",
        template: "cursor-style = block",
        apply: |config, value| {
            config.cursor_shape = match value {
                "block" => CursorShape::Block,
                "bar" => CursorShape::Bar,
                "underline" => CursorShape::Underline,
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.cursor_shape = CursorShape::default(),
        show: |config| {
            vec![
                match config.cursor_shape {
                    CursorShape::Block => "block",
                    CursorShape::Bar => "bar",
                    CursorShape::Underline => "underline",
                }
                .to_string(),
            ]
        },
    },
    Key {
        name: "cursor-blink",
        description: "Whether the cursor blinks at startup. A program can change it.",
        reload: Reload::Live,
        file_level: false,
        values: "true or false",
        template: "cursor-blink = true",
        apply: |config, value| {
            config.cursor_blink = boolean(value)?;
            Ok(())
        },
        reset: |config| config.cursor_blink = Config::default().cursor_blink,
        show: |config| vec![config.cursor_blink.to_string()],
    },
    Key {
        name: "cursor-blink-style",
        description: "How the cursor blinks: `blink` turns on and off, `expand` shrinks to nothing from the center and grows back. `expand` uses more CPU while the cursor blinks. It has no effect with cursor-blink = false.",
        reload: Reload::Live,
        file_level: false,
        values: "blink or expand",
        template: "cursor-blink-style = blink",
        apply: |config, value| {
            config.cursor_blink_style = match value {
                "blink" => BlinkStyle::Blink,
                "expand" => BlinkStyle::Expand,
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.cursor_blink_style = BlinkStyle::default(),
        show: |config| {
            vec![
                match config.cursor_blink_style {
                    BlinkStyle::Blink => "blink",
                    BlinkStyle::Expand => "expand",
                }
                .to_string(),
            ]
        },
    },
    Key {
        name: "background-opacity",
        description: "How much of the default background shows: 1 is opaque and 0 is invisible. Text, colored backgrounds and the cursor stay opaque.",
        reload: Reload::Live,
        file_level: false,
        values: "a number from 0 to 1",
        template: "background-opacity = 1",
        apply: |config, value| {
            let opacity: f32 = value.parse().map_err(|_| Invalid)?;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(Invalid);
            }
            config.background_opacity = opacity;
            Ok(())
        },
        reset: |config| config.background_opacity = Config::default().background_opacity,
        show: |config| vec![config.background_opacity.to_string()],
    },
    Key {
        name: "background-blur",
        description: "Blurs what is behind the window. It shows only when background-opacity is below 1. `true` is intensity 20.",
        reload: Reload::Live,
        file_level: false,
        values: "true, false or a whole number from 0 to 100",
        template: "background-blur = false",
        apply: |config, value| {
            config.background_blur = match value {
                "true" => BLUR_TRUE,
                "false" => 0,
                _ => integer(value, BLUR_MAX)?,
            };
            Ok(())
        },
        reset: |config| config.background_blur = Config::default().background_blur,
        show: |config| {
            vec![match config.background_blur {
                0 => "false".to_string(),
                blur => blur.to_string(),
            }]
        },
    },
    Key {
        name: "quit-after-last-window-closed",
        description: "Whether closing the window ends Bamboo. With false, as other macOS applications do, Bamboo stays in the Dock without a window, and clicking its icon opens a new one.",
        reload: Reload::Live,
        file_level: false,
        values: "true or false",
        template: "quit-after-last-window-closed = false",
        apply: |config, value| {
            config.quit_after_last_window_closed = boolean(value)?;
            Ok(())
        },
        reset: |config| config.quit_after_last_window_closed = false,
        show: |config| vec![config.quit_after_last_window_closed.to_string()],
    },
    Key {
        name: "log-level",
        description: "What Bamboo writes to its log (~/Library/Logs/Bamboo/bamboo.log): a level (trace, debug, info, warn, error, off), parts of Bamboo with their level (`bamboo_term::unsupported=debug`), or both separated by commas. The variable BAMBOO_LOG, when set, takes its place.",
        reload: Reload::Live,
        file_level: false,
        values: "a level, target=level, or several separated by commas",
        template: "log-level = info",
        apply: |config, value| {
            if !valid_log_filter(value) {
                return Err(Invalid);
            }
            config.log_level = value.to_owned();
            Ok(())
        },
        reset: |config| config.log_level = "info".to_string(),
        show: |config| vec![config.log_level.clone()],
    },
    Key {
        name: "window-save-state",
        description: "Whether the windows of the sidebar and their tabs, with their names and folders, are saved when Bamboo closes and opened again when it opens. `never` saves nothing and removes what was saved. The size and the place of the window are remembered either way.",
        reload: Reload::Live,
        file_level: false,
        values: "always or never",
        template: "window-save-state = never",
        apply: |config, value| {
            config.save_state = match value {
                "always" => SaveState::Always,
                "never" => SaveState::Never,
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.save_state = SaveState::default(),
        show: |config| {
            vec![match config.save_state {
                SaveState::Always => "always".to_string(),
                SaveState::Never => "never".to_string(),
            }]
        },
    },
    Key {
        name: "working-directory",
        description: "Where the shell of a new tab starts: `inherit` is the directory of the active tab, `home` the home directory. A new window of the sidebar, and the first tab, start where Bamboo was started, or in the home directory when that is `/`. A folder that does not exist falls back to the home directory.",
        reload: Reload::Live,
        file_level: false,
        values: "inherit, home or a path that starts with / or ~",
        template: "working-directory = inherit",
        apply: |config, value| {
            config.working_directory = match value {
                "inherit" => WorkingDirectory::Inherit,
                "home" => WorkingDirectory::Home,
                path if path.starts_with('/') || path == "~" || path.starts_with("~/") => {
                    WorkingDirectory::Path(path.into())
                }
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.working_directory = WorkingDirectory::default(),
        show: |config| {
            vec![match &config.working_directory {
                WorkingDirectory::Inherit => "inherit".to_string(),
                WorkingDirectory::Home => "home".to_string(),
                WorkingDirectory::Path(path) => path.display().to_string(),
            }]
        },
    },
    Key {
        name: "shell-integration",
        description: "Whether a new session loads Bamboo's zsh integration: `auto` when the shell is named zsh, `zsh` whatever its name, `none` never. With `none` it can be loaded by hand from .zshrc with `source \"$BAMBOO_RESOURCES/shell-integration/zsh/bamboo.zsh\"`.",
        reload: Reload::Live,
        file_level: false,
        values: "auto, zsh or none",
        template: "shell-integration = auto",
        apply: |config, value| {
            config.shell_integration = match value {
                "auto" => ShellIntegration::Auto,
                "zsh" => ShellIntegration::Zsh,
                "none" => ShellIntegration::None,
                _ => return Err(Invalid),
            };
            Ok(())
        },
        reset: |config| config.shell_integration = ShellIntegration::default(),
        show: |config| {
            vec![
                match config.shell_integration {
                    ShellIntegration::Auto => "auto",
                    ShellIntegration::Zsh => "zsh",
                    ShellIntegration::None => "none",
                }
                .to_string(),
            ]
        },
    },
];

const TEMPLATE_HEADER: &str = "\
# Bamboo configuration.
#
# Save it as $BAMBOO_CONFIG, $XDG_CONFIG_HOME/bamboo/bamboo.conf or
# ~/.config/bamboo/bamboo.conf, whichever exists first.
#
# One `key = value` per line. A `#` at the start of a line, or after a space and
# followed by a space, starts a comment. `key =` with no value brings back the default.
# A line with a mistake is skipped and the rest of the file is still applied.
";

/// The commented template that `bamboo +show-config --default` prints: every key with
/// its description, what it accepts and its default.
pub fn default_template() -> String {
    let mut out = String::from(TEMPLATE_HEADER);
    for key in KEYS {
        out.push('\n');
        out.push_str(&format!("# {}\n", key.description));
        out.push_str(&format!("# Accepts: {}.\n", key.values));
        out.push_str(match key.reload {
            Reload::Live => "# Applied as soon as the file is saved.\n",
            Reload::Restart => "# Needs a restart to apply.\n",
        });
        out.push_str(key.template);
        out.push('\n');
    }
    out
}

/// The configuration in effect, as `.conf` text that reads back as the same one.
pub fn effective(config: &Config) -> String {
    let mut out = String::new();
    for key in KEYS.iter().filter(|key| !key.file_level) {
        let lines = (key.show)(config);
        if lines.is_empty() {
            out.push_str(&format!("# {} =\n", key.name));
        }
        for value in lines {
            out.push_str(&format!("{} = {value}\n", key.name));
        }
    }
    out
}
