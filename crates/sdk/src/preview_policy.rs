//! Resolved synthetic host declarations; never consent or native commands.
use crate::{
    auto_hide::AutoHidePolicy, commands::CommandPolicy, file_chooser::FileChooserPolicy,
    gestures::GesturePolicy, sidebar::SidebarPolicy, split_view::SplitViewPolicy,
    tab_actions::TabActionPolicy, theme::ThemePolicy, toolbar::ToolbarPolicy, MockHost, ModEntry,
    ValidatedMod,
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
    Gestures(GesturePolicy),
    TabActions(TabActionPolicy),
    AutoHide(AutoHidePolicy),
    SplitView(SplitViewPolicy),
}

impl ValidatedMod {
    /// The policy that the declared defaults select. Tab layouts have none.
    pub fn default_policy(&self) -> Option<PreviewPolicy> {
        Some(match &self.entry {
            ModEntry::Tabs(_) => return None,
            ModEntry::FileChooser(policy) => PreviewPolicy::FileChooser(*policy.default_policy()),
            ModEntry::Toolbar(policy) => PreviewPolicy::Toolbar(*policy.default_policy()),
            ModEntry::Theme(theme) => PreviewPolicy::Theme(theme.default_palette()),
            ModEntry::Commands(policy) => PreviewPolicy::Commands(policy.default_policy().clone()),
            ModEntry::Sidebar(policy) => PreviewPolicy::Sidebar(policy.default_policy().clone()),
            ModEntry::Gestures(policy) => PreviewPolicy::Gestures(policy.default_policy().clone()),
            ModEntry::TabActions(policy) => PreviewPolicy::TabActions(*policy.default_policy()),
            ModEntry::AutoHide(policy) => PreviewPolicy::AutoHide(policy.default_policy().clone()),
            ModEntry::SplitView(policy) => PreviewPolicy::SplitView(*policy.default_policy()),
        })
    }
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
        if let Some(policy) = self.sidebar() {
            return Some(PreviewPolicy::Sidebar(policy.clone()));
        }
        if let Some(policy) = self.gestures(private) {
            return Some(PreviewPolicy::Gestures(policy.clone()));
        }
        if let Some(policy) = self.tab_actions(private) {
            return Some(PreviewPolicy::TabActions(*policy));
        }
        if let Some(policy) = self.auto_hide(private) {
            return Some(PreviewPolicy::AutoHide(policy.clone()));
        }
        self.split_view(private)
            .copied()
            .map(PreviewPolicy::SplitView)
    }
}
