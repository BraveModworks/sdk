//! Declarative, revision-scoped tab group decisions for a trusted browser host.
use crate::{invalid, SdkError};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::num::NonZeroU32;

mod drag;
pub use drag::{DragFeedback, DragHit, DragSample, DropEdge, DropTarget, GroupDrag, GroupDrop};

pub const CAPABILITY: &str = "ui.tab-groups";
pub const MAX_TABS: usize = 512;
pub type TabId = NonZeroU32;
pub type GroupId = NonZeroU32;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabGroupPolicy {
    version: u8,
    #[serde(default, deserialize_with = "present")]
    drag: Option<DragPolicy>,
    #[serde(default)]
    collapse_inactive: bool,
    #[serde(default)]
    restore_last_active: bool,
    #[serde(default)]
    ungroup: bool,
    #[serde(default)]
    appearance: Appearance,
    #[serde(default, deserialize_with = "present")]
    max_members: Option<u16>,
    #[serde(default, deserialize_with = "present")]
    max_members_setting: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DragPolicy {
    dwell_ms: u16,
    #[serde(default)]
    reorder_members: bool,
    #[serde(default)]
    unstack_to_primary: bool,
    #[serde(default)]
    dissolve_unnamed_singleton: bool,
    #[serde(default)]
    hold_other_tabs: bool,
    #[serde(default)]
    animate_member_reorder: bool,
}

/// Presentation preferences for a trusted host's active tab capture.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DragPresentation {
    pub hold_other_tabs: bool,
    pub animate_member_reorder: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Appearance {
    #[serde(default)]
    member_count: bool,
    #[serde(default)]
    representative: bool,
}

pub(crate) fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub group: Option<GroupId>,
    pub pinned: bool,
    pub split: bool,
}

impl Tab {
    fn movable(self) -> bool {
        !self.pinned && !self.split
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub collapsed: bool,
    pub named: bool,
    pub saved: bool,
}

/// Input for a fresh, supported, regular tab strip. IDs are scoped to
/// one strip lifetime and must never be reused within that lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabGroupModel {
    pub revision: u64,
    /// All members in native order, including members of collapsed groups.
    pub tabs: Vec<Tab>,
    pub groups: Vec<Group>,
    pub active: TabId,
    pub single_selection: bool,
    pub editable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupIntent {
    pub revision: u64,
    pub action: GroupAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupAction {
    Create {
        source: TabId,
        target: TabId,
    },
    MoveTo {
        source: TabId,
        group: GroupId,
        dissolve_previous: bool,
    },
    Reorder {
        source: TabId,
        target: TabId,
        edge: DropEdge,
    },
    Remove {
        source: TabId,
        anchor: DropTarget,
        edge: DropEdge,
        dissolve_previous: bool,
    },
    Ungroup {
        group: GroupId,
    },
    SetCollapsed {
        group: GroupId,
        collapsed: bool,
    },
    Activate {
        group: GroupId,
        member: TabId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupAppearance {
    pub revision: u64,
    pub member_count: Option<u8>,
    /// Draw the host's tab title and icon with the native group color.
    pub representative: Option<TabId>,
}

impl TabGroupModel {
    pub fn valid(&self) -> bool {
        if self.revision == 0 || self.tabs.len() > MAX_TABS || self.groups.len() > MAX_TABS {
            return false;
        }
        let tabs: BTreeSet<_> = self.tabs.iter().map(|tab| tab.id).collect();
        let groups: BTreeSet<_> = self.groups.iter().map(|group| group.id).collect();
        let used_groups: BTreeSet<_> = self.tabs.iter().filter_map(|tab| tab.group).collect();
        tabs.len() == self.tabs.len()
            && tabs.contains(&self.active)
            && groups.len() == self.groups.len()
            && used_groups == groups
    }

    fn interactive(&self) -> bool {
        self.editable && self.single_selection && self.valid()
    }

    fn tab(&self, id: TabId) -> Option<Tab> {
        self.tabs.iter().copied().find(|tab| tab.id == id)
    }

    fn group(&self, id: GroupId) -> Option<Group> {
        self.groups.iter().copied().find(|group| group.id == id)
    }

    fn members(&self, group: GroupId) -> impl Iterator<Item = Tab> + '_ {
        self.tabs
            .iter()
            .copied()
            .filter(move |tab| tab.group == Some(group))
    }

    fn representative(&self, group: GroupId, last_active: Option<TabId>) -> Option<TabId> {
        let mut members = self.members(group);
        let first = members.next()?.id;
        Some(
            last_active
                .filter(|id| *id == first || members.any(|tab| tab.id == *id))
                .unwrap_or(first),
        )
    }

    fn intent(&self, action: GroupAction) -> GroupIntent {
        GroupIntent {
            revision: self.revision,
            action,
        }
    }
}

impl TabGroupPolicy {
    pub(crate) fn validate(&self) -> Result<(), SdkError> {
        if self.version != 1
            || self.drag.as_ref().is_some_and(|drag| {
                !(100..=1000).contains(&drag.dwell_ms)
                    || (drag.dissolve_unnamed_singleton && !drag.unstack_to_primary)
                    || (drag.animate_member_reorder && !drag.reorder_members)
            })
        {
            return Err(invalid("invalid tab group policy version or drag options"));
        }
        if self
            .max_members
            .is_some_and(|limit| !(2..=MAX_TABS).contains(&usize::from(limit)))
        {
            return Err(invalid("tab group maxMembers must be between 2 and 512"));
        }
        if self.max_members_setting.as_deref().is_some_and(|key| {
            key.is_empty()
                || key.len() > 48
                || !key.as_bytes()[0].is_ascii_lowercase()
                || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }) {
            return Err(invalid("invalid tab group maxMembersSetting key"));
        }
        if self.drag.is_none()
            && !self.collapse_inactive
            && !self.restore_last_active
            && !self.ungroup
            && self.appearance == Appearance::default()
        {
            return Err(invalid("tab group policy must enable a feature"));
        }
        Ok(())
    }

    /// Maximum tabs allowed in one stack (`2..=MAX_TABS`, defaulting to `MAX_TABS`).
    pub fn max_members(&self) -> usize {
        usize::from(self.max_members.unwrap_or(MAX_TABS as u16))
    }

    /// Optional setting key from `settings.schema.json` overriding `max_members`.
    pub fn max_members_setting(&self) -> Option<&str> {
        self.max_members_setting.as_deref()
    }

    /// Return a copy of this policy with an explicit validated per-stack cap.
    pub fn with_max_members(&self, limit: u16) -> Result<Self, SdkError> {
        if !(2..=MAX_TABS).contains(&usize::from(limit)) {
            return Err(invalid("tab group maxMembers must be between 2 and 512"));
        }
        let mut policy = self.clone();
        policy.max_members = Some(limit);
        Ok(policy)
    }

    /// Keeps native presentation by default. The host applies these preferences
    /// only for an eligible local drag and follows the system motion setting.
    pub fn drag_presentation(&self) -> DragPresentation {
        self.drag
            .as_ref()
            .map_or_else(DragPresentation::default, |drag| DragPresentation {
                hold_other_tabs: drag.hold_other_tabs,
                animate_member_reorder: drag.animate_member_reorder,
            })
    }

    /// Apply at most one change before capturing the native model again.
    /// Defer this during native dispatch and while a drag is active.
    pub fn next_collapse(&self, model: &TabGroupModel) -> Option<GroupIntent> {
        if !self.collapse_inactive || self.validate().is_err() || !model.interactive() {
            return None;
        }
        let active = model.tab(model.active)?.group;
        let candidate = active
            .and_then(|id| model.group(id))
            .filter(|group| group.collapsed && model.members(group.id).all(Tab::movable))
            .or_else(|| {
                model.groups.iter().copied().find(|group| {
                    Some(group.id) != active
                        && !group.collapsed
                        && model.members(group.id).all(Tab::movable)
                })
            })?;
        Some(model.intent(GroupAction::SetCollapsed {
            group: candidate.id,
            collapsed: Some(candidate.id) != active,
        }))
    }

    /// Resolve a trusted native group-header activation after expansion.
    pub fn activate_member(
        &self,
        model: &TabGroupModel,
        group: GroupId,
        last_active: Option<TabId>,
    ) -> Option<GroupIntent> {
        if !self.restore_last_active
            || self.validate().is_err()
            || !model.interactive()
            || model.group(group)?.collapsed
        {
            return None;
        }
        let member = model.representative(group, last_active)?;
        if !model.tab(member)?.movable() {
            return None;
        }
        Some(model.intent(GroupAction::Activate { group, member }))
    }

    /// Resolve a native Ungroup command within the same current model.
    pub fn ungroup(&self, model: &TabGroupModel, group: GroupId) -> Option<GroupIntent> {
        if !self.ungroup
            || self.validate().is_err()
            || !model.interactive()
            || model.group(group).is_none()
            || !model.members(group).all(Tab::movable)
        {
            return None;
        }
        Some(model.intent(GroupAction::Ungroup { group }))
    }

    pub fn appearance(
        &self,
        model: &TabGroupModel,
        group: GroupId,
        last_active: Option<TabId>,
    ) -> Option<GroupAppearance> {
        if self.validate().is_err() || !model.valid() {
            return None;
        }
        let group = model.group(group)?;
        if group.named || group.saved {
            return None;
        }
        let member_count = self
            .appearance
            .member_count
            .then(|| u8::try_from(model.members(group.id).count()).unwrap_or(u8::MAX));
        let representative = if self.appearance.representative {
            model.representative(group.id, last_active)
        } else {
            None
        };
        if member_count.is_none() && representative.is_none() {
            return None;
        }
        Some(GroupAppearance {
            revision: model.revision,
            member_count,
            representative,
        })
    }
}
