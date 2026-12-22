//! Host-owned colors for an eligible, non-security chrome region.
use super::{invalid, SdkError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb([u8; 3]);

impl TryFrom<String> for Rgb {
    type Error = SdkError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let bytes = value.as_bytes();
        if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(u8::is_ascii_hexdigit) {
            return Err(invalid("expected an opaque #RRGGBB color"));
        }
        let mut rgb = [0; 3];
        for (i, channel) in rgb.iter_mut().enumerate() {
            *channel = u8::from_str_radix(&value[1 + i * 2..3 + i * 2], 16)
                .map_err(|_| invalid("invalid RGB channel"))?;
        }
        Ok(Self(rgb))
    }
}

impl From<Rgb> for String {
    fn from(rgb: Rgb) -> Self {
        let [r, g, b] = rgb.channels();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

impl Rgb {
    pub fn channels(self) -> [u8; 3] {
        self.0
    }

    fn luminance(self) -> f64 {
        let linear = self.0.map(|channel| {
            let srgb = f64::from(channel) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    }

    pub fn contrast(self, other: Self) -> f64 {
        let a = self.luminance();
        let b = other.luminance();
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ThemePolicy {
    pub schema_version: u32,
    pub surface: Rgb,
    pub foreground: Rgb,
    pub accent: Rgb,
    pub accent_foreground: Rgb,
}

/// Slot declared by a validated static theme. Each package ships a full fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeClaim {
    /// Exclusive ownership of all four colors.
    Whole,
    /// Surface and foreground colors.
    Surface,
    /// Accent and accent foreground colors.
    Accent,
}

/// Compose one fallback or two complementary claims, independent of order.
/// The inputs and the final palette must all meet the contrast requirements.
/// Hosts still enforce grants and call [`ThemePolicy::effective`] for each view.
pub fn compose_theme(parts: &[(ThemeClaim, ThemePolicy)]) -> Result<ThemePolicy, SdkError> {
    use ThemeClaim::{Accent, Surface};
    match parts {
        [(_, policy)] => policy.validate(),
        [(Surface, surface), (Accent, accent)] | [(Accent, accent), (Surface, surface)] => {
            surface.validate()?;
            accent.validate()?;
            ThemePolicy {
                accent: accent.accent,
                accent_foreground: accent.accent_foreground,
                ..*surface
            }
            .validate()
        }
        [] => Err(invalid("expected a theme claim")),
        _ => Err(invalid("conflicting theme claims")),
    }
}

impl ThemePolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1
            || self.foreground.contrast(self.surface) < 4.5
            || self.accent_foreground.contrast(self.accent) < 4.5
            || self.accent.contrast(self.surface) < 3.0
        {
            return Err(invalid("theme schema or contrast requirements not met"));
        }
        Ok(self)
    }

    /// Never override forced colors, high contrast, or private-window chrome.
    /// The inputs come from a trusted host, not the package.
    pub fn effective(self, private: bool, accessibility_override: bool) -> Option<Self> {
        if private || accessibility_override {
            None
        } else {
            self.validate().ok()
        }
    }
}
