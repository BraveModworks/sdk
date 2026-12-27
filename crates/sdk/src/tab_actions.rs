//! Declarative mouse actions on the tab strip. The host owns the native tabs.
use super::{
    actions::{BrowserAction, InputContext, WheelDirection},
    invalid,
    tab_groups::{present, MAX_TABS},
    SdkError,
};
use serde::{Deserialize, Serialize};

const MAX_WHEEL_INTERVAL_MS: u16 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DoubleClick {
    pub action: BrowserAction,
    /// Pinned tabs ignore the double-click unless the author opts in.
    #[serde(default)]
    pub include_pinned: bool,
}

/// Switch tabs by scrolling over the tab strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabWheel {
    /// Shortest time between two switches, so a trackpad doesn't skip tabs.
    pub min_interval_ms: u16,
    #[serde(default)]
    pub wrap: bool,
    #[serde(default)]
    pub reverse: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TabActionPolicy {
    pub schema_version: u32,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub double_click: Option<DoubleClick>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub wheel: Option<TabWheel>,
}

/// One input over the tab strip with the facts needed to decide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum TabInput {
    DoubleClick {
        pinned: bool,
        /// The pointer is on a tab button, such as close or mute.
        on_button: bool,
    },
    Wheel {
        direction: WheelDirection,
        since_last_switch_ms: u32,
        active: u16,
        count: u16,
        /// The strip overflows and the browser scrolls it with the wheel.
        strip_scrolls: bool,
    },
}

/// A typed intent. The host revalidates its live tab strip before acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TabDecision {
    Run { action: BrowserAction },
    Activate { index: u16 },
}

impl TabActionPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1 || (self.double_click.is_none() && self.wheel.is_none()) {
            return Err(invalid("invalid tab action schema or no action declared"));
        }
        if self.double_click.is_some_and(|click| {
            !matches!(
                click.action,
                BrowserAction::CloseTab | BrowserAction::Reload | BrowserAction::ScrollToTop
            )
        }) {
            return Err(invalid(
                "double-click supports closeTab, reload or scrollToTop",
            ));
        }
        if self
            .wheel
            .is_some_and(|wheel| wheel.min_interval_ms > MAX_WHEEL_INTERVAL_MS)
        {
            return Err(invalid("wheel interval must be at most 500 ms"));
        }
        Ok(self)
    }

    /// Decide one input. `None` keeps the native tab strip behavior.
    pub fn decide(&self, context: InputContext, input: TabInput) -> Option<TabDecision> {
        if !context.eligible() {
            return None;
        }
        match input {
            TabInput::DoubleClick { pinned, on_button } => {
                let click = self.double_click?;
                (!on_button && (click.include_pinned || !pinned)).then_some(TabDecision::Run {
                    action: click.action,
                })
            }
            TabInput::Wheel {
                direction,
                since_last_switch_ms,
                active,
                count,
                strip_scrolls,
            } => {
                let wheel = self.wheel?;
                if strip_scrolls || since_last_switch_ms < u32::from(wheel.min_interval_ms) {
                    return None;
                }
                let index = wheel.target(direction, active, count)?;
                Some(TabDecision::Activate { index })
            }
        }
    }
}

impl TabWheel {
    fn target(self, direction: WheelDirection, active: u16, count: u16) -> Option<u16> {
        if count < 2 || usize::from(count) > MAX_TABS || active >= count {
            return None;
        }
        let forward = (direction == WheelDirection::Down) != self.reverse;
        let last = count - 1;
        match (forward, active) {
            (true, index) if index == last => self.wrap.then_some(0),
            (true, index) => Some(index + 1),
            (false, 0) => self.wrap.then_some(last),
            (false, index) => Some(index - 1),
        }
    }
}
