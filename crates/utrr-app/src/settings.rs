//! What the application takes from the configuration, in the types of the renderer and
//! the terminal.

use utrr_config::{Config, CursorShape};
use utrr_render::{Palette, Rgb};
use utrr_term::{CursorShape as TermCursorShape, CursorStyle};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub font_size_pt: f32,
    /// Horizontal and vertical window padding, in points.
    pub padding_pt: (f32, f32),
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    pub palette: Palette,
    pub cursor_style: CursorStyle,
}

fn rgb(color: utrr_config::Color) -> Rgb {
    Rgb {
        r: color.r,
        g: color.g,
        b: color.b,
    }
}

impl Settings {
    pub fn from_config(config: &Config) -> Self {
        let mut colors = [Rgb::from_hex(0); 256];
        for (target, color) in colors.iter_mut().zip(&config.palette) {
            *target = rgb(*color);
        }
        Self {
            font_size_pt: config.font_size,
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Settings {
        let (config, warnings) = utrr_config::parse(text);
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
}
