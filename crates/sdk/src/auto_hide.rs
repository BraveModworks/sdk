//! Declarative auto-hide for browser bars. The host owns the real toolbar and
//! must show it whenever people need it to judge or control the page.
use super::{invalid, SdkError};
use serde::{Deserialize, Serialize};

/// A page can't hide a change of site: the bars stay visible this long after
/// the origin changes, whatever the package declares.
pub const ORIGIN_NOTICE_MS: u64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BarRegion {
    Toolbar,
    BookmarkBar,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoHidePolicy {
    pub schema_version: u32,
    pub regions: Vec<BarRegion>,
    /// Height of the area at the top edge that reveals hidden bars.
    pub reveal_zone_px: u16,
    pub reveal_delay_ms: u16,
    pub hide_delay_ms: u16,
}

impl AutoHidePolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        let regions_valid = match self.regions.as_slice() {
            [_] => true,
            [first, second] => first != second,
            _ => false,
        };
        if self.schema_version != 1
            || !regions_valid
            || !(1..=16).contains(&self.reveal_zone_px)
            || self.reveal_delay_ms > 1_000
            || !(200..=5_000).contains(&self.hide_delay_ms)
        {
            return Err(invalid("invalid auto-hide schema, regions or timing"));
        }
        Ok(self)
    }
}

/// Reasons to keep the bars visible. Packages can't turn any of them off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VisibilityHold {
    KeyboardFocus,
    OpenMenu,
    PermissionPrompt,
    SecurityWarning,
    TabDrag,
    Accessibility,
}

/// What the host sees at one moment, on a clock that never runs backwards.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoHideObservation {
    pub at_ms: u64,
    /// Distance from the top edge of the window. Absent when the pointer is
    /// outside the window.
    #[serde(default)]
    pub pointer_px: Option<u16>,
    /// Height of the hideable bars when they are visible.
    pub region_height_px: u16,
    #[serde(default)]
    pub origin_changed: bool,
    #[serde(default)]
    pub holds: Vec<VisibilityHold>,
}

/// Visibility for one public window. Drop it to restore the native bars on
/// disable, revocation, full screen or window close.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoHideSession {
    policy: AutoHidePolicy,
    visible: bool,
    pending_since: Option<u64>,
    notice_until: u64,
    last_ms: u64,
}

impl AutoHideSession {
    /// Bars start visible. A manifest is not consent: the host grants the
    /// exact package before it creates a session.
    pub fn new(policy: &AutoHidePolicy) -> Self {
        Self {
            policy: policy.clone(),
            visible: true,
            pending_since: None,
            notice_until: 0,
            last_ms: 0,
        }
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Apply one observation and return whether the bars are visible.
    /// A stale observation is refused and shows the bars.
    pub fn observe(&mut self, observation: &AutoHideObservation) -> Result<bool, SdkError> {
        let now = observation.at_ms;
        if now < self.last_ms {
            self.show();
            return Err(invalid("stale auto-hide observation"));
        }
        self.last_ms = now;
        if observation.origin_changed {
            self.notice_until = now.saturating_add(ORIGIN_NOTICE_MS);
        }
        if now < self.notice_until || !observation.holds.is_empty() {
            self.show();
            return Ok(true);
        }
        let near = observation
            .pointer_px
            .is_some_and(|distance| distance < self.reach(observation.region_height_px));
        if near == self.visible {
            self.pending_since = None;
            return Ok(self.visible);
        }
        let since = *self.pending_since.get_or_insert(now);
        let delay = if near {
            self.policy.reveal_delay_ms
        } else {
            self.policy.hide_delay_ms
        };
        if now - since >= u64::from(delay) {
            self.visible = near;
            self.pending_since = None;
        }
        Ok(self.visible)
    }

    fn show(&mut self) {
        self.visible = true;
        self.pending_since = None;
    }

    /// Hidden bars react to the reveal zone. Visible bars stay while the
    /// pointer is anywhere on them.
    fn reach(&self, region_height_px: u16) -> u16 {
        if self.visible {
            region_height_px.max(self.policy.reveal_zone_px)
        } else {
            self.policy.reveal_zone_px
        }
    }
}
