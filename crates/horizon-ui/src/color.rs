#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const OBSIDIAN: Self = Self::rgb_u8(14, 16, 22);
    pub const GLASS_RIM: Self = Self::rgba(1.0, 1.0, 1.0, 0.14);
    pub const GLASS_SPECULAR: Self = Self::rgba(1.0, 1.0, 1.0, 0.30);
    pub const TEXT_PRIMARY: Self = Self::rgba(1.0, 1.0, 1.0, 0.96);
    pub const TEXT_SECONDARY: Self = Self::rgba(1.0, 1.0, 1.0, 0.64);
    pub const TEXT_MUTED: Self = Self::rgba(1.0, 1.0, 1.0, 0.42);
    pub const EMERALD: Self = Self::rgb_u8(52, 211, 153);
    pub const AMBER: Self = Self::rgb_u8(251, 191, 36);
    pub const ROSE: Self = Self::rgb_u8(248, 113, 113);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb_u8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    pub const fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    pub fn from_rgb_f32(rgb: [f32; 3], a: f32) -> Self {
        Self {
            r: rgb[0].clamp(0.0, 1.0),
            g: rgb[1].clamp(0.0, 1.0),
            b: rgb[2].clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(Self::rgb_u8(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()?;
                Some(Self::rgba_u8(r, g, b, a))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing_and_lerp() {
        let c = Color::from_hex("#0078D4").unwrap();
        assert!((c.r - 0.0).abs() < 0.01);
        assert!((c.g - 120.0 / 255.0).abs() < 0.01);
        assert!((c.b - 212.0 / 255.0).abs() < 0.01);
        assert!(Color::from_hex("bad").is_none());

        let mid = Color::rgba(0.0, 0.0, 0.0, 0.0).lerp(Color::WHITE, 0.5);
        assert!((mid.r - 0.5).abs() < 1e-5);
        assert!((mid.a - 0.5).abs() < 1e-5);
    }
}
