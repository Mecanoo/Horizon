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

    // Apple HIG + MUJI neutral graphite palette ("Silencio Nativo")
    pub const GLASS_BASE: Self = Self::rgb_u8(22, 23, 26); // #16171A
    pub const GLASS_ELEVATED: Self = Self::rgb_u8(30, 31, 36); // #1E1F24
    pub const OBSIDIAN: Self = Self::GLASS_BASE;
    pub const HAIRLINE: Self = Self::rgba(1.0, 1.0, 1.0, 0.085);
    pub const GLASS_RIM: Self = Self::rgba(1.0, 1.0, 1.0, 0.11);
    pub const GLASS_SPECULAR: Self = Self::rgba(1.0, 1.0, 1.0, 0.22);

    pub const TEXT_PRIMARY: Self = Self::rgba_u8(245, 245, 247, 245); // #F5F5F7
    pub const TEXT_SECONDARY: Self = Self::rgba_u8(154, 154, 160, 224); // #9A9AA0
    pub const TEXT_MUTED: Self = Self::rgba_u8(104, 104, 112, 195); // #686870

    // Quiet semantic colors (no neon)
    pub const OK: Self = Self::rgb_u8(108, 203, 95);
    pub const WARN: Self = Self::rgb_u8(232, 179, 86);
    pub const DANGER: Self = Self::rgb_u8(229, 98, 98);

    // Backwards-compatible aliases
    pub const EMERALD: Self = Self::OK;
    pub const AMBER: Self = Self::WARN;
    pub const ROSE: Self = Self::DANGER;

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

/// Computes a mathematically concentric inner border radius (`outer - padding`, min 4.0).
pub const fn nested_radius(outer: f32, padding: f32) -> f32 {
    let r = outer - padding;
    if r < 4.0 { 4.0 } else { r }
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

    #[test]
    fn nested_radius_is_concentric_with_floor() {
        assert!((nested_radius(20.0, 6.0) - 14.0).abs() < 1e-5);
        assert!((nested_radius(22.0, 10.0) - 12.0).abs() < 1e-5);
        assert!((nested_radius(8.0, 10.0) - 4.0).abs() < 1e-5);
    }
}
