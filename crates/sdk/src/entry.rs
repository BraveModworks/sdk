//! Fixed package entry identities shared by validation and bundle encoding.
use super::{invalid, SdkError};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PayloadKind {
    Tabs,
    FileChooser,
    Toolbar,
    Theme,
    Commands,
    Sidebar,
    Gestures,
    TabActions,
    AutoHide,
    SplitView,
}

impl PayloadKind {
    pub(super) const ALL: [Self; 10] = [
        Self::Tabs,
        Self::FileChooser,
        Self::Toolbar,
        Self::Theme,
        Self::Commands,
        Self::Sidebar,
        Self::Gestures,
        Self::TabActions,
        Self::AutoHide,
        Self::SplitView,
    ];

    pub(super) const fn path(self) -> &'static str {
        match self {
            Self::Tabs => "layout.json",
            Self::FileChooser => "file-chooser.json",
            Self::Toolbar => "toolbar.json",
            Self::Theme => "theme.json",
            Self::Commands => "commands.json",
            Self::Sidebar => "sidebar.json",
            Self::Gestures => "gestures.json",
            Self::TabActions => "tab-actions.json",
            Self::AutoHide => "auto-hide.json",
            Self::SplitView => "split-view.json",
        }
    }

    pub(super) const fn magic(self) -> &'static [u8; 8] {
        match self {
            Self::Tabs => b"BMSDEV01",
            Self::FileChooser => b"BMSDEV02",
            Self::Toolbar => b"BMSDEV03",
            Self::Theme => b"BMSDEV04",
            Self::Commands => b"BMSDEV05",
            Self::Sidebar => b"BMSDEV06",
            Self::Gestures => b"BMSDEV07",
            Self::TabActions => b"BMSDEV08",
            Self::AutoHide => b"BMSDEV09",
            Self::SplitView => b"BMSDEV10",
        }
    }

    pub(super) const fn host_capability(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Tabs => None,
            Self::FileChooser => Some(("ui.file-chooser", "file-chooser")),
            Self::Toolbar => Some(("ui.layout.toolbar", "toolbar")),
            Self::Theme => Some(("ui.theme", "chrome-theme")),
            Self::Commands => Some(("ui.command", "chrome-commands")),
            Self::Sidebar => Some(("ui.sidebar", "chrome-sidebar")),
            Self::Gestures => Some(("ui.gestures", "mouse-gestures")),
            Self::TabActions => Some(("ui.tab-actions", "tab-actions")),
            Self::AutoHide => Some(("ui.auto-hide", "bar-visibility")),
            Self::SplitView => Some(("ui.split-view", "split-view")),
        }
    }

    pub(super) fn from_names(names: &BTreeSet<String>) -> Result<Self, SdkError> {
        let mut kinds = Self::ALL
            .into_iter()
            .filter(|kind| names.contains(kind.path()));
        let kind = kinds
            .next()
            .ok_or_else(|| invalid("missing fixed package payload"))?;
        if kinds.next().is_some() {
            return Err(invalid("package needs exactly one fixed payload"));
        }
        Ok(kind)
    }

    pub(super) fn from_magic(bytes: &[u8]) -> Result<Self, SdkError> {
        Self::ALL
            .into_iter()
            .find(|kind| bytes.starts_with(kind.magic()))
            .ok_or_else(|| invalid("invalid unsigned developer bundle header"))
    }
}
