use std::collections::HashMap;

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Bar,
}

/// How the program running in the terminal asked the cursor to look (DECSCUSR).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorStyle {
    pub shape: CursorShape,
    pub blinking: bool,
}

impl CursorStyle {
    /// The style at startup and after a reset: a blinking block. The configuration file
    /// will choose it in increment 4.
    pub const DEFAULT: Self = Self {
        shape: CursorShape::Block,
        blinking: true,
    };

    /// The style that `CSI Ps SP q` asks for, or `None` for a value outside `0..=6`.
    pub fn from_decscusr(value: u16) -> Option<Self> {
        let (shape, blinking) = match value {
            0 => return Some(Self::DEFAULT),
            1 => (CursorShape::Block, true),
            2 => (CursorShape::Block, false),
            3 => (CursorShape::Underline, true),
            4 => (CursorShape::Underline, false),
            5 => (CursorShape::Bar, true),
            6 => (CursorShape::Bar, false),
            _ => return None,
        };
        Some(Self { shape, blinking })
    }
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A color as a program asked for it, before any palette is applied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Color {
    /// The terminal's default foreground, background or underline color.
    #[default]
    Default,
    /// An entry of the 256-color palette: 0-15 ANSI, 16-231 cube, 232-255 grays.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// The shape of the underline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Curly,
    Dotted,
    Dashed,
}

/// Boolean text attributes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Attrs(u8);

impl Attrs {
    pub const BOLD: Self = Self(1 << 0);
    pub const DIM: Self = Self(1 << 1);
    pub const ITALIC: Self = Self(1 << 2);
    pub const INVERSE: Self = Self(1 << 3);
    pub const HIDDEN: Self = Self(1 << 4);
    pub const STRIKETHROUGH: Self = Self(1 << 5);
    pub const BLINK: Self = Self(1 << 6);

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn set(&mut self, other: Self, on: bool) {
        if on {
            self.0 |= other.0;
        } else {
            self.0 &= !other.0;
        }
    }
}

/// Everything SGR can change about how a cell looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub underline_color: Color,
    pub underline: Underline,
    pub attrs: Attrs,
    /// The hyperlink of the text (`OSC 8`), an index into the terminal's links; `0` is
    /// none. It is not drawn, and `SGR 0` keeps it.
    pub link: u16,
}

/// The interned styles of a session. Cells store only an index into it.
///
/// Equal styles share one entry, so the table grows with the number of *distinct*
/// styles, not with the amount of text. Index `0` is always the default style.
#[derive(Debug)]
pub struct StyleTable {
    styles: Vec<Style>,
    indices: HashMap<Style, u16>,
}

impl Default for StyleTable {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleTable {
    pub fn new() -> Self {
        Self {
            styles: vec![Style::default()],
            indices: HashMap::from([(Style::default(), 0)]),
        }
    }

    /// The index of `style`, adding it the first time it is seen.
    ///
    /// A table holds up to 65 536 styles. When it is full, new styles use the default
    /// style (index `0`) instead of failing.
    pub fn intern(&mut self, style: Style) -> u16 {
        if let Some(&index) = self.indices.get(&style) {
            return index;
        }
        let Ok(index) = u16::try_from(self.styles.len()) else {
            tracing::warn!("style table full, using the default style");
            return 0;
        };
        self.styles.push(style);
        self.indices.insert(style, index);
        index
    }

    /// The style at `index`; an unknown index gives the default style.
    pub fn get(&self, index: u16) -> Style {
        self.styles
            .get(usize::from(index))
            .copied()
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.styles.len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red() -> Style {
        Style {
            fg: Color::Indexed(1),
            ..Style::default()
        }
    }

    #[test]
    fn index_zero_is_the_default_style() {
        let table = StyleTable::new();
        assert_eq!(table.get(0), Style::default());
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn the_default_style_interns_to_zero() {
        let mut table = StyleTable::new();
        assert_eq!(table.intern(Style::default()), 0);
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn equal_styles_share_an_index() {
        let mut table = StyleTable::new();
        let a = table.intern(red());
        let b = table.intern(red());
        assert_eq!(a, b);
        assert_eq!(table.get(a), red());
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn different_styles_get_different_indices() {
        let mut table = StyleTable::new();
        let mut bold = red();
        bold.attrs.set(Attrs::BOLD, true);
        assert_ne!(table.intern(red()), table.intern(bold));
    }

    #[test]
    fn a_full_table_falls_back_to_the_default_style() {
        let mut table = StyleTable::new();
        for n in 1..=u32::from(u16::MAX) {
            let style = Style {
                fg: Color::Rgb((n >> 8) as u8, n as u8, 7),
                ..Style::default()
            };
            assert_eq!(u32::from(table.intern(style)), n);
        }
        assert_eq!(table.len(), 65536);
        let extra = Style {
            bg: Color::Indexed(9),
            ..Style::default()
        };
        assert_eq!(table.intern(extra), 0);
        // Styles already in the table keep working.
        assert_eq!(table.intern(table.get(100)), 100);
    }

    #[test]
    fn decscusr_values_map_to_shape_and_blinking() {
        let style = |value| CursorStyle::from_decscusr(value).unwrap();
        assert_eq!(style(0), CursorStyle::DEFAULT);
        assert_eq!(
            (style(1).shape, style(1).blinking),
            (CursorShape::Block, true)
        );
        assert_eq!(
            (style(2).shape, style(2).blinking),
            (CursorShape::Block, false)
        );
        assert_eq!(
            (style(3).shape, style(3).blinking),
            (CursorShape::Underline, true)
        );
        assert_eq!(
            (style(4).shape, style(4).blinking),
            (CursorShape::Underline, false)
        );
        assert_eq!(
            (style(5).shape, style(5).blinking),
            (CursorShape::Bar, true)
        );
        assert_eq!(
            (style(6).shape, style(6).blinking),
            (CursorShape::Bar, false)
        );
        assert_eq!(CursorStyle::from_decscusr(7), None);
        assert_eq!(CursorStyle::from_decscusr(u16::MAX), None);
    }

    #[test]
    fn attrs_set_and_clear() {
        let mut attrs = Attrs::default();
        attrs.set(Attrs::BOLD, true);
        attrs.set(Attrs::ITALIC, true);
        attrs.set(Attrs::BOLD, false);
        assert!(!attrs.contains(Attrs::BOLD));
        assert!(attrs.contains(Attrs::ITALIC));
    }
}
