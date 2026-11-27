/// A color, as `#rrggbb` in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn from_hex(hex: u32) -> Self {
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
        }
    }

    /// Reads `#rrggbb`, with any case.
    pub fn parse(text: &str) -> Result<Self, String> {
        let digits = text
            .strip_prefix('#')
            .ok_or_else(|| format!("expected a color like #rrggbb, found `{text}`"))?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!("expected a color like #rrggbb, found `{text}`"));
        }
        let value = u32::from_str_radix(digits, 16).map_err(|error| error.to_string())?;
        Ok(Self::from_hex(value))
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_six_digits_in_any_case() {
        assert_eq!(Color::parse("#1a1b26"), Ok(Color::from_hex(0x1a1b26)));
        assert_eq!(Color::parse("#FFaa00"), Ok(Color::from_hex(0xffaa00)));
    }

    #[test]
    fn rejects_anything_else() {
        for text in ["1a1b26", "#1a1b2", "#1a1b266", "#12345g", "#fff", "", "#"] {
            assert!(Color::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn displays_lowercase_and_round_trips() {
        let color = Color::from_hex(0x0a0bc0);
        assert_eq!(color.to_string(), "#0a0bc0");
        assert_eq!(Color::parse(&color.to_string()), Ok(color));
    }
}
