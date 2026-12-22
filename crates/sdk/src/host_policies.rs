//! Host-owned capability declarations; static accessors never resolve settings.
use crate::{
    commands::CommandPolicy,
    file_chooser::FileChooserPolicy,
    policy_presets::PolicyPresets,
    sidebar::SidebarPolicy,
    theme::ThemePolicy,
    theme_presets::{ThemeDefinition, ThemePresets},
    toolbar::ToolbarPolicy,
    ModEntry, ThemeClaim, ValidatedMod,
};

impl ValidatedMod {
    /// Fixed host-owned chooser policy, not a user grant. Presets require a
    /// separately reviewed settings-aware native consumer.
    pub fn file_chooser(&self) -> Option<FileChooserPolicy> {
        match &self.entry {
            ModEntry::FileChooser(policy) => policy.static_policy().copied(),
            _ => None,
        }
    }

    pub fn file_chooser_presets(&self) -> Option<&PolicyPresets<FileChooserPolicy>> {
        match &self.entry {
            ModEntry::FileChooser(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed toolbar policy; no activation authority.
    pub fn toolbar(&self) -> Option<ToolbarPolicy> {
        match &self.entry {
            ModEntry::Toolbar(policy) => policy.static_policy().copied(),
            _ => None,
        }
    }

    pub fn toolbar_presets(&self) -> Option<&PolicyPresets<ToolbarPolicy>> {
        match &self.entry {
            ModEntry::Toolbar(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed eligible chrome palette; no activation authority.
    pub fn theme(&self) -> Option<ThemePolicy> {
        match &self.entry {
            ModEntry::Theme(ThemeDefinition::Static(policy, _)) => Some(*policy),
            _ => None,
        }
    }

    /// Slot ownership for a static palette. Presets and other policies return None.
    pub fn theme_claim(&self) -> Option<ThemeClaim> {
        match &self.entry {
            ModEntry::Theme(ThemeDefinition::Static(_, claim)) => Some(*claim),
            _ => None,
        }
    }

    pub fn theme_presets(&self) -> Option<&ThemePresets> {
        match &self.entry {
            ModEntry::Theme(ThemeDefinition::Presets(presets)) => Some(presets),
            _ => None,
        }
    }

    /// Fixed button declarations; not consent or executable handlers.
    pub fn commands(&self) -> Option<&CommandPolicy> {
        match &self.entry {
            ModEntry::Commands(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn commands_presets(&self) -> Option<&PolicyPresets<CommandPolicy>> {
        match &self.entry {
            ModEntry::Commands(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed panel declaration; does not open a panel or authorize actions.
    pub fn sidebar(&self) -> Option<&SidebarPolicy> {
        match &self.entry {
            ModEntry::Sidebar(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn sidebar_presets(&self) -> Option<&PolicyPresets<SidebarPolicy>> {
        match &self.entry {
            ModEntry::Sidebar(policy) => policy.presets(),
            _ => None,
        }
    }
}
