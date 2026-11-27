/// An opaque 8-bit-per-channel color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Builds a color from a `0xRRGGBB` value.
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
        }
    }

    /// Converts to a wgpu color without any transfer-function conversion.
    ///
    /// The surface uses a non-sRGB format, so the hex value is shown as written.
    pub(crate) fn to_wgpu(self) -> wgpu::Color {
        wgpu::Color {
            r: f64::from(self.r) / 255.0,
            g: f64::from(self.g) / 255.0,
            b: f64::from(self.b) / 255.0,
            a: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_hex_splits_channels() {
        assert_eq!(
            Rgb::from_hex(0x1a1b26),
            Rgb {
                r: 0x1a,
                g: 0x1b,
                b: 0x26
            }
        );
    }

    #[test]
    fn to_wgpu_maps_extremes() {
        let black = Rgb::from_hex(0x000000).to_wgpu();
        let white = Rgb::from_hex(0xffffff).to_wgpu();
        assert_eq!((black.r, black.g, black.b, black.a), (0.0, 0.0, 0.0, 1.0));
        assert_eq!((white.r, white.g, white.b, white.a), (1.0, 1.0, 1.0, 1.0));
    }
}
