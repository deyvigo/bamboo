use utrr_term::Color;

use crate::Rgb;

/// The 16 ANSI colors: eight normal, then eight bright. They are fixed for now; the
/// configuration file will replace them in increment 4.
const ANSI: [u32; 16] = [
    0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6, // normal
    0x414868, 0xff899d, 0x9fe044, 0xfaba4a, 0x8db0ff, 0xc7a9ff, 0xa4daff, 0xc0caf5, // bright
];

/// The six intensities of each channel of the 6×6×6 color cube.
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// The color of entry `index` of the 256-color palette.
pub(crate) fn indexed(index: u8) -> Rgb {
    match index {
        0..=15 => Rgb::from_hex(ANSI[usize::from(index)]),
        16..=231 => {
            let n = usize::from(index - 16);
            Rgb {
                r: CUBE_LEVELS[n / 36],
                g: CUBE_LEVELS[n / 6 % 6],
                b: CUBE_LEVELS[n % 6],
            }
        }
        232..=255 => {
            let gray = 8 + 10 * (index - 232);
            Rgb {
                r: gray,
                g: gray,
                b: gray,
            }
        }
    }
}

/// Resolves `color`, using `default` for [`Color::Default`].
pub(crate) fn resolve(color: Color, default: Rgb) -> Rgb {
    match color {
        Color::Default => default,
        Color::Indexed(index) => indexed(index),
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
        assert_eq!(resolve(Color::Default, default), default);
        assert_eq!(
            resolve(Color::Indexed(196), default),
            Rgb::from_hex(0xff0000)
        );
        assert_eq!(
            resolve(Color::Rgb(1, 2, 3), default),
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
