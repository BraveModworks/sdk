//! Host-owned capability declarations; static accessors never resolve settings.
use crate::{
    auto_hide::AutoHidePolicy,
    commands::CommandPolicy,
    entry::PayloadKind,
    file_chooser::FileChooserPolicy,
    form_settings::FormSchema,
    gestures::GesturePolicy,
    invalid,
    policy_presets::{PolicyDefinition, PolicyPresets},
    sidebar::SidebarPolicy,
    split_view::SplitViewPolicy,
    tab_actions::TabActionPolicy,
    theme::ThemePolicy,
    theme_presets::{ThemeDefinition, ThemePresets},
    toolbar::ToolbarPolicy,
    ModEntry, SdkError, ThemeClaim, ValidatedMod,
};
use serde::de::DeserializeOwned;

impl ModEntry {
    /// Parse and validate the fixed payload of a host-owned policy package.
    pub(crate) fn parse_host_policy(
        kind: PayloadKind,
        payload: &[u8],
        schema: Option<&FormSchema>,
        theme_claim: ThemeClaim,
    ) -> Result<Self, SdkError> {
        let source = PolicySource {
            payload,
            path: kind.path(),
            schema,
        };
        Ok(match kind {
            PayloadKind::Tabs => return Err(invalid("expected host-owned policy")),
            PayloadKind::Theme => {
                Self::Theme(ThemeDefinition::parse(payload, schema, theme_claim)?)
            }
            PayloadKind::FileChooser => {
                Self::FileChooser(source.parse(FileChooserPolicy::validate)?)
            }
            PayloadKind::Toolbar => Self::Toolbar(source.parse(ToolbarPolicy::validate)?),
            PayloadKind::Commands => Self::Commands(source.parse(CommandPolicy::validate)?),
            PayloadKind::Sidebar => Self::Sidebar(source.parse(SidebarPolicy::validate)?),
            PayloadKind::Gestures => Self::Gestures(source.parse(GesturePolicy::validate)?),
            PayloadKind::TabActions => Self::TabActions(source.parse(TabActionPolicy::validate)?),
            PayloadKind::AutoHide => Self::AutoHide(source.parse(AutoHidePolicy::validate)?),
            PayloadKind::SplitView => Self::SplitView(source.parse(SplitViewPolicy::validate)?),
        })
    }
}

struct PolicySource<'a> {
    payload: &'a [u8],
    path: &'a str,
    schema: Option<&'a FormSchema>,
}

impl PolicySource<'_> {
    fn parse<P: DeserializeOwned>(
        &self,
        validate: impl Fn(P) -> Result<P, SdkError>,
    ) -> Result<PolicyDefinition<P>, SdkError> {
        PolicyDefinition::parse(self.payload, self.path, self.schema, validate)
    }
}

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

    /// Fixed gesture bindings; not consent to capture input.
    pub fn gestures(&self) -> Option<&GesturePolicy> {
        match &self.entry {
            ModEntry::Gestures(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn gestures_presets(&self) -> Option<&PolicyPresets<GesturePolicy>> {
        match &self.entry {
            ModEntry::Gestures(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed tab strip mouse actions; not consent to change tabs.
    pub fn tab_actions(&self) -> Option<&TabActionPolicy> {
        match &self.entry {
            ModEntry::TabActions(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn tab_actions_presets(&self) -> Option<&PolicyPresets<TabActionPolicy>> {
        match &self.entry {
            ModEntry::TabActions(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed bar visibility timing; not consent to hide browser UI.
    pub fn auto_hide(&self) -> Option<&AutoHidePolicy> {
        match &self.entry {
            ModEntry::AutoHide(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn auto_hide_presets(&self) -> Option<&PolicyPresets<AutoHidePolicy>> {
        match &self.entry {
            ModEntry::AutoHide(policy) => policy.presets(),
            _ => None,
        }
    }

    /// Fixed tiling rules; not consent to arrange tabs.
    pub fn split_view(&self) -> Option<&SplitViewPolicy> {
        match &self.entry {
            ModEntry::SplitView(policy) => policy.static_policy(),
            _ => None,
        }
    }

    pub fn split_view_presets(&self) -> Option<&PolicyPresets<SplitViewPolicy>> {
        match &self.entry {
            ModEntry::SplitView(policy) => policy.presets(),
            _ => None,
        }
    }
}
