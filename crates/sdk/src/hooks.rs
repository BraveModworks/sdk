//! Typed semantic hook events and bounded intents. Native callback binding and
//! permission enforcement belong to the trusted host, not to the SDK.
use crate::{
    row_layout::{plan_rows, plan_rows_compressed, RowIntent, RowItem},
    rows::RowModel,
    ValidatedMod,
};
use serde::{Deserialize, Serialize};

/// Stable semantic hook identity, independent of Brave symbols and addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowserHook {
    #[serde(rename = "tab-strip.rows")]
    TabStripRows,
}

impl BrowserHook {
    /// Package declaration only; the host must separately verify grants,
    /// browser compatibility, session scope and runtime availability.
    pub fn declared_by(self, package: &ValidatedMod) -> bool {
        match self {
            Self::TabStripRows => package.has_tab_layout() && package.has_rows(),
        }
    }
}

/// The latest scoped observation. An absent model means the host cannot
/// offer row placement; consumers must keep stock behavior.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "hook", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum BrowserHookEvent {
    #[serde(rename = "tab-strip.rows")]
    TabStripRows {
        revision: u64,
        model: Option<RowModel>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowHookIntent {
    pub revision: u64,
    pub rows: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookError {
    InvalidObservation,
    Unavailable,
    InvalidAssignment,
    InsufficientSpace,
}

impl BrowserHookEvent {
    pub fn hook(&self) -> BrowserHook {
        match self {
            Self::TabStripRows { .. } => BrowserHook::TabStripRows,
        }
    }

    pub fn valid(&self) -> bool {
        match self {
            Self::TabStripRows { revision, model } => {
                *revision != 0 && model.as_ref().is_none_or(RowModel::valid)
            }
        }
    }

    /// Prepare a positional row claim from exactly this observation.
    /// No native object, pointer, symbol, or user content is exposed.
    /// The host must still revalidate revision, grant, slot and actual geometry.
    pub fn claim_rows(&self, rows: Vec<u8>) -> Result<RowHookIntent, HookError> {
        self.claim_rows_inner(rows, false)
    }

    /// Like [`Self::claim_rows`], allowing compressed overlap placement on crowded rows.
    pub fn claim_rows_compressed(&self, rows: Vec<u8>) -> Result<RowHookIntent, HookError> {
        self.claim_rows_inner(rows, true)
    }

    fn claim_rows_inner(
        &self,
        rows: Vec<u8>,
        allow_overlap: bool,
    ) -> Result<RowHookIntent, HookError> {
        if !self.valid() {
            return Err(HookError::InvalidObservation);
        }
        let Self::TabStripRows { revision, model } = self;
        let model = model.as_ref().ok_or(HookError::Unavailable)?;
        let row_count = model
            .assignment_rows(&rows)
            .ok_or(HookError::InvalidAssignment)?;
        let items = model
            .items
            .iter()
            .zip(&rows)
            .enumerate()
            .map(|(index, (member, &row))| RowItem {
                id: index as u32 + 1,
                row,
                preferred_width_px: member.0,
                min_width_px: member.1,
            })
            .collect();
        let intent = RowIntent {
            width_px: model.width_px,
            height_px: model.height_px,
            gap_px: model.gap_px,
            row_gap_px: model.row_gap_px,
            row_count,
            items,
        };
        let planned = if allow_overlap {
            plan_rows_compressed(&intent)
        } else {
            plan_rows(&intent)
        };
        planned.map_err(|_| HookError::InsufficientSpace)?;
        Ok(RowHookIntent {
            revision: *revision,
            rows,
        })
    }
}
