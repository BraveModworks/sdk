//! Bounded host-owned toolbar spacing preferences; no browser or guest access.
use super::{invalid, SdkError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolbarPolicy {
    pub schema_version: u32,
    pub button_gap_px: u8,
    pub horizontal_padding_px: u8,
}

impl ToolbarPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1
            || self.button_gap_px > 8
            || !(4..=16).contains(&self.horizontal_padding_px)
        {
            return Err(invalid(
                "toolbar dimensions outside provisional mock bounds",
            ));
        }
        Ok(self)
    }
}
