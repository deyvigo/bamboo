/// One character cell of the grid, 8 bytes in total.
///
/// Colors and underline are not stored here: `style` indexes a per-session style
/// table that arrives with colors (increment 2), so the cell stays small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Cell {
    pub ch: char,
    /// Index into the style table. `0` is the default style.
    pub style: u16,
    /// Cell flags, see the constants of [`Cell`].
    pub flags: u16,
}

impl Cell {
    /// The character is protected: selective erase (DECSED, DECSEL) leaves it alone.
    pub const PROTECTED: u16 = 1;
    /// The left half of a character two cells wide: it holds the character, and the cell
    /// to its right is its [`Cell::SPACER`].
    pub const WIDE: u16 = 2;
    /// The right half of a character two cells wide: a blank with the style of the
    /// character, which always follows a [`Cell::WIDE`].
    pub const SPACER: u16 = 4;

    /// The last cell of a row whose line goes on in the next one: the text wrapped at the
    /// end of the row, it was not a line break. It tells copying to join the two rows.
    pub const WRAPLINE: u16 = 8;
    /// A blank left at the end of a row by a wide character that did not fit and went
    /// to the next one. It is not text: copying skips it.
    pub const WRAP_PAD: u16 = 16;

    /// An empty cell: a space with the default style.
    pub const BLANK: Self = Self {
        ch: ' ',
        style: 0,
        flags: 0,
    };
}

impl Default for Cell {
    fn default() -> Self {
        Self::BLANK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_is_8_bytes() {
        assert_eq!(size_of::<Cell>(), 8);
    }

    #[test]
    fn default_cell_is_blank() {
        assert_eq!(Cell::default().ch, ' ');
        assert_eq!(Cell::default().style, 0);
    }
}
