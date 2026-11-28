//! Resolved synthetic host declarations; never consent or native commands.
use crate::{
    commands::CommandPolicy, file_chooser::FileChooserPolicy, sidebar::SidebarPolicy,
    theme::ThemePolicy, toolbar::ToolbarPolicy, MockHost,
};
use serde::Serialize;

/// A snapshot for local preview UI or diagnostics. A sidebar declaration does
/// not mean its panel is open; theme is subject to the supplied stock context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "policy", rename_all = "camelCase")]
pub enum PreviewPolicy {
    FileChooser(FileChooserPolicy),
    Toolbar(ToolbarPolicy),
    Theme(ThemePolicy),
    Commands(CommandPolicy),
    Sidebar(SidebarPolicy),
}

impl MockHost {
    /// Resolve the current synthetic declaration, without opening a panel or
    /// executing a command. Private contexts always receive stock.
    pub fn preview_policy(
        &self,
        private: bool,
        accessibility_override: bool,
    ) -> Option<PreviewPolicy> {
        if private {
            return None;
        }
        if let Some(policy) = self.file_chooser() {
            return Some(PreviewPolicy::FileChooser(policy));
        }
        if let Some(policy) = self.toolbar() {
            return Some(PreviewPolicy::Toolbar(policy));
        }
        if let Some(policy) = self.theme(private, accessibility_override) {
            return Some(PreviewPolicy::Theme(policy));
        }
        if let Some(policy) = self.commands() {
            return Some(PreviewPolicy::Commands(policy.clone()));
        }
        self.sidebar().cloned().map(PreviewPolicy::Sidebar)
    }
}
