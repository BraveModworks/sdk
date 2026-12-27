//! Host-owned browser actions for attested pointer input.
//! An action names a native command. It never carries a URL, tab or page data.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BrowserAction {
    GoBack,
    GoForward,
    Reload,
    NewTab,
    CloseTab,
    ReopenClosedTab,
    PreviousTab,
    NextTab,
    ScrollToTop,
    ScrollToBottom,
}

/// Facts the trusted host attests for one physical input. Packages never
/// supply these, and a missing fact must be reported as ineligible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputContext {
    pub private: bool,
    pub user_gesture: bool,
    /// The page captured this input, for example with pointer lock or a
    /// cancelled mouse event. Pages that use the input always win.
    pub used_by_page: bool,
}

impl InputContext {
    pub(crate) const fn eligible(self) -> bool {
        self.user_gesture && !self.private && !self.used_by_page
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WheelDirection {
    Up,
    Down,
}
