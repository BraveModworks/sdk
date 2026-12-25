//! Browser platforms that one package covers.
//!
//! A package holds declarative data only: no executables, paths or per-system
//! entries. The host on each platform turns the same bytes into native work,
//! so authors publish one bundle and never build per operating system.
use super::ValidatedMod;
use serde::{Deserialize, Serialize};

/// A Brave desktop platform, named as in listings and verified builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Platform {
    #[serde(rename = "windows-x64")]
    WindowsX64,
    #[serde(rename = "linux-x64")]
    LinuxX64,
}

impl Platform {
    pub const ALL: [Self; 2] = [Self::WindowsX64, Self::LinuxX64];

    pub const fn id(self) -> &'static str {
        match self {
            Self::WindowsX64 => "windows-x64",
            Self::LinuxX64 => "linux-x64",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|platform| platform.id() == id)
    }

    /// The platform this code was built for, or `None` when hosts don't support it.
    pub const fn current() -> Option<Self> {
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            Some(Self::WindowsX64)
        } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            Some(Self::LinuxX64)
        } else {
            None
        }
    }
}

/// Font families that usually come with one operating system. Fonts are the
/// only names in a package that can mean something different per system.
const WINDOWS_FONTS: [&str; 16] = [
    "Bahnschrift",
    "Calibri",
    "Cambria",
    "Candara",
    "Cascadia Code",
    "Cascadia Mono",
    "Consolas",
    "Constantia",
    "Corbel",
    "Franklin Gothic Medium",
    "Lucida Console",
    "Microsoft Sans Serif",
    "Segoe Print",
    "Segoe UI",
    "Segoe UI Variable",
    "Tahoma",
];
const LINUX_FONTS: [&str; 10] = [
    "Adwaita Sans",
    "Cantarell",
    "DejaVu Sans",
    "DejaVu Sans Mono",
    "DejaVu Serif",
    "Liberation Mono",
    "Liberation Sans",
    "Liberation Serif",
    "Ubuntu",
    "Ubuntu Mono",
];

fn missing_on(font: &str) -> Option<&'static str> {
    let listed = |fonts: &[&str]| fonts.iter().any(|name| name.eq_ignore_ascii_case(font));
    if listed(&WINDOWS_FONTS) {
        Some("Linux")
    } else if listed(&LINUX_FONTS) {
        Some("Windows")
    } else {
        None
    }
}

impl ValidatedMod {
    /// Every platform a validated package covers. This describes the package
    /// format; each host still checks its own browser build and grants.
    pub const fn platforms(&self) -> &'static [Platform] {
        &Platform::ALL
    }

    /// Advice for authors about values that may differ between systems.
    /// Notes never make a package invalid.
    pub fn portability_notes(&self) -> Vec<String> {
        let Some(schema) = self.form_settings() else {
            return Vec::new();
        };
        schema
            .defaults()
            .iter()
            .filter(|(key, _)| schema.is_font_setting(key))
            .filter_map(|(key, value)| {
                let font = value.as_str()?;
                let system = missing_on(font)?;
                Some(format!(
                    "setting \"{key}\" defaults to \"{font}\", which {system} doesn't usually \
                     include. People there can choose another installed font."
                ))
            })
            .collect()
    }
}
