//! The table of keys: one place says what each key accepts, its default and its
//! description, and the parser, the template and `+show-config` all read it.

use crate::config::default_palette;
use crate::{Color, Config, CursorShape};

/// Whether a change to the key reaches a running uTrr.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reload {
    /// Applied when the file is saved.
    Live,
    /// Read at startup only: a change needs a restart.
    #[allow(dead_code)] // No key needs it yet; the first one that does uses it.
    Restart,
}

pub(crate) struct Key {
    pub name: &'static str,
    pub description: &'static str,
    pub reload: Reload,
    /// What the key accepts, for the template.
    pub values: &'static str,
    /// The line of the template: the default, or a commented example when there is none.
    pub template: &'static str,
    /// Sets the key from the text after the `=`.
    pub apply: fn(&mut Config, &str) -> Result<(), String>,
    /// Puts the key back to its default (`key =` with no value).
    pub reset: fn(&mut Config),
    /// The lines `key = value` that give the value in `config` again.
    pub show: fn(&Config) -> Vec<String>,
}

/// Keys of `configuracion.md` that uTrr does not apply yet. They are accepted and ignored
/// without a warning, so a file copied from the documentation does not fill the log.
pub(crate) const PENDING: &[&str] = &[
    "theme",
    "include",
    "font-weight",
    "font-weight-bold",
    "font-features",
    "font-ligatures-cursor",
    "line-height",
    "letter-spacing",
    "selection-background",
    "background-opacity",
    "background-blur",
    "window-save-state",
    "tab-bar-height",
    "tab-show-close-button",
    "tab-title-format",
    "sidebar-position",
    "sidebar-visible",
    "sidebar-width",
    "sidebar-animation",
    "sidebar-show-cwd",
    "shell",
    "shell-args",
    "shell-integration",
    "working-directory",
    "macos-option-as-alt",
    "scrollback-lines",
    "scrollback-limit",
    "keybind",
    "keybind-sequence-timeout",
];

pub(crate) fn find(name: &str) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.name == name)
}

fn integer(text: &str, name: &str, max: u32) -> Result<u32, String> {
    let value: u32 = text
        .parse()
        .map_err(|_| format!("`{name}` expects a whole number, found `{text}`"))?;
    if value > max {
        return Err(format!("`{name}` must be at most {max}, found {value}"));
    }
    Ok(value)
}

fn boolean(text: &str, name: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("`{name}` expects true or false, found `{text}`")),
    }
}

pub(crate) static KEYS: &[Key] = &[
    Key {
        name: "font-family",
        description: "The font family. Repeat it for fallbacks. Read but not applied yet.",
        reload: Reload::Live,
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
        name: "font-size",
        description: "The font size in points.",
        reload: Reload::Live,
        values: "a number from 4 to 128",
        template: "font-size = 14",
        apply: |config, value| {
            let size: f32 = value
                .parse()
                .map_err(|_| format!("`font-size` expects a number, found `{value}`"))?;
            if !size.is_finite() || !(4.0..=128.0).contains(&size) {
                return Err(format!(
                    "`font-size` must be from 4 to 128, found `{value}`"
                ));
            }
            config.font_size = size;
            Ok(())
        },
        reset: |config| config.font_size = Config::default().font_size,
        show: |config| vec![config.font_size.to_string()],
    },
    Key {
        name: "background",
        description: "The background color.",
        reload: Reload::Live,
        values: "#rrggbb",
        template: "background = #1a1b26",
        apply: |config, value| {
            config.background = Color::parse(value)?;
            Ok(())
        },
        reset: |config| config.background = Config::default().background,
        show: |config| vec![config.background.to_string()],
    },
    Key {
        name: "foreground",
        description: "The text color.",
        reload: Reload::Live,
        values: "#rrggbb",
        template: "foreground = #c0caf5",
        apply: |config, value| {
            config.foreground = Color::parse(value)?;
            Ok(())
        },
        reset: |config| config.foreground = Config::default().foreground,
        show: |config| vec![config.foreground.to_string()],
    },
    Key {
        name: "cursor-color",
        description: "The cursor color. Without it, the cursor takes the text color.",
        reload: Reload::Live,
        values: "#rrggbb",
        template: "# cursor-color = #c0caf5",
        apply: |config, value| {
            config.cursor_color = Some(Color::parse(value)?);
            Ok(())
        },
        reset: |config| config.cursor_color = None,
        show: |config| match config.cursor_color {
            Some(color) => vec![color.to_string()],
            None => Vec::new(),
        },
    },
    Key {
        name: "palette",
        description: "Replaces one color of the 256-color palette. Repeat it for more.",
        reload: Reload::Live,
        values: "N=#rrggbb, with N from 0 to 255",
        template: "# palette = 1=#f7768e",
        apply: |config, value| {
            let (index, color) = value
                .split_once('=')
                .ok_or_else(|| format!("`palette` expects N=#rrggbb, found `{value}`"))?;
            let index: u32 = index.trim().parse().map_err(|_| {
                format!("`palette` expects a number from 0 to 255 before `=`, found `{index}`")
            })?;
            let index = usize::try_from(index)
                .ok()
                .filter(|index| *index < 256)
                .ok_or_else(|| format!("`palette` index must be from 0 to 255, found {index}"))?;
            config.palette[index] = Color::parse(color.trim())?;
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
        name: "window-padding-x",
        description: "The horizontal window padding, in points.",
        reload: Reload::Live,
        values: "a whole number from 0 to 256",
        template: "window-padding-x = 8",
        apply: |config, value| {
            config.padding.0 = integer(value, "window-padding-x", 256)?;
            Ok(())
        },
        reset: |config| config.padding.0 = Config::default().padding.0,
        show: |config| vec![config.padding.0.to_string()],
    },
    Key {
        name: "window-padding-y",
        description: "The vertical window padding, in points.",
        reload: Reload::Live,
        values: "a whole number from 0 to 256",
        template: "window-padding-y = 6",
        apply: |config, value| {
            config.padding.1 = integer(value, "window-padding-y", 256)?;
            Ok(())
        },
        reset: |config| config.padding.1 = Config::default().padding.1,
        show: |config| vec![config.padding.1.to_string()],
    },
    Key {
        name: "cursor-style",
        description: "The shape of the cursor at startup. A program can change it.",
        reload: Reload::Live,
        values: "block, bar or underline",
        template: "cursor-style = block",
        apply: |config, value| {
            config.cursor_shape = match value {
                "block" => CursorShape::Block,
                "bar" => CursorShape::Bar,
                "underline" => CursorShape::Underline,
                _ => {
                    return Err(format!(
                        "`cursor-style` expects block, bar or underline, found `{value}`"
                    ));
                }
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
        values: "true or false",
        template: "cursor-blink = true",
        apply: |config, value| {
            config.cursor_blink = boolean(value, "cursor-blink")?;
            Ok(())
        },
        reset: |config| config.cursor_blink = Config::default().cursor_blink,
        show: |config| vec![config.cursor_blink.to_string()],
    },
];

const TEMPLATE_HEADER: &str = "\
# uTrr configuration.
#
# Save it as $UTRR_CONFIG, $XDG_CONFIG_HOME/utrr/utrr.conf or
# ~/.config/utrr/utrr.conf, whichever exists first.
#
# One `key = value` per line. A `#` at the start of a line, or after a space and
# followed by a space, starts a comment. `key =` with no value brings back the default.
# A line with a mistake is skipped and the rest of the file is still applied.
";

/// The commented template that `utrr +show-config --default` prints: every key with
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
    for key in KEYS {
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
