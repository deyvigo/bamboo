use bamboo_term::Color;

use crate::Rgb;

/// The 256 colors a program can pick by index, set from the configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette([Rgb; 256]);

impl Palette {
    pub fn new(colors: [Rgb; 256]) -> Self {
        Self(colors)
    }

    /// The color of entry `index`.
    pub(crate) fn get(&self, index: u8) -> Rgb {
        self.0[usize::from(index)]
    }

    /// The standard palette (tokyo night ANSI colors, the 6×6×6 cube and the grays), as
    /// the configuration gives it by default. Only the tests need it here.
    #[cfg(test)]
    pub(crate) fn standard() -> Self {
        const ANSI: [u32; 16] = [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5,
        ];
        const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        let mut colors = [Rgb::from_hex(0); 256];
        for (index, color) in colors.iter_mut().enumerate() {
            *color = match index {
                0..=15 => Rgb::from_hex(ANSI[index]),
                16..=231 => {
                    let n = index - 16;
                    Rgb {
                        r: CUBE_LEVELS[n / 36],
                        g: CUBE_LEVELS[n / 6 % 6],
                        b: CUBE_LEVELS[n % 6],
                    }
                }
                _ => {
                    let gray = 8 + 10 * (index - 232) as u8;
                    Rgb {
                        r: gray,
                        g: gray,
                        b: gray,
                    }
                }
            };
        }
        Self(colors)
    }
}

/// The color of entry `index` of the standard palette, for the tests.
#[cfg(test)]
pub(crate) fn indexed(index: u8) -> Rgb {
    Palette::standard().get(index)
}

/// Resolves `color` against `palette`, using `default` for [`Color::Default`].
pub(crate) fn resolve(color: Color, default: Rgb, palette: &Palette) -> Rgb {
    match color {
        Color::Default => default,
        Color::Indexed(index) => palette.get(index),
        Color::Rgb(r, g, b) => Rgb { r, g, b },
    }
}

/// Mixes `from` towards `to`; `amount` is the share of `to`, out of 256.
pub(crate) fn mix(from: Rgb, to: Rgb, amount: u32) -> Rgb {
    let channel =
        |a: u8, b: u8| ((u32::from(a) * (256 - amount) + u32::from(b) * amount) / 256) as u8;
    Rgb {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sixteen_are_the_ansi_colors() {
        assert_eq!(indexed(1), Rgb::from_hex(0xf7768e));
        assert_eq!(indexed(15), Rgb::from_hex(0xc0caf5));
    }

    #[test]
    fn the_cube_covers_black_to_white() {
        assert_eq!(indexed(16), Rgb::from_hex(0x000000));
        assert_eq!(indexed(231), Rgb::from_hex(0xffffff));
        assert_eq!(indexed(196), Rgb::from_hex(0xff0000));
        assert_eq!(indexed(21), Rgb::from_hex(0x0000ff));
        assert_eq!(indexed(208), Rgb::from_hex(0xff8700));
    }

    #[test]
    fn the_grays_run_from_8_to_238() {
        assert_eq!(indexed(232), Rgb::from_hex(0x080808));
        assert_eq!(indexed(255), Rgb::from_hex(0xeeeeee));
    }

    #[test]
    fn every_index_resolves() {
        for index in 0..=255u8 {
            let _ = indexed(index);
        }
    }

    #[test]
    fn resolve_picks_the_default_the_palette_or_the_literal_color() {
        let default = Rgb::from_hex(0x123456);
        let palette = Palette::standard();
        assert_eq!(resolve(Color::Default, default, &palette), default);
        assert_eq!(
            resolve(Color::Indexed(196), default, &palette),
            Rgb::from_hex(0xff0000)
        );
        assert_eq!(
            resolve(Color::Rgb(1, 2, 3), default, &palette),
            Rgb::from_hex(0x010203)
        );
    }

    #[test]
    fn mixing_interpolates_between_two_colors() {
        let black = Rgb::from_hex(0);
        let white = Rgb::from_hex(0xffffff);
        assert_eq!(mix(black, white, 0), black);
        assert_eq!(mix(black, white, 128), Rgb::from_hex(0x7f7f7f));
    }
}
