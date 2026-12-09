//! Bounded author-defined row rules. No executable callbacks or native access.
use crate::{
    hooks::{BrowserHookEvent, HookError, RowHookIntent},
    invalid,
    rows::{RowMember, RowModel, MAX_ROW_COUNT, MAX_ROW_GROUPS},
    tab_groups::{present, TabGroupPolicy},
    Layout, SdkError,
};
use serde::Deserialize;

const MAX_RULES: usize = 8;
const MAX_RULE_MIN_MEMBERS: u8 = 32;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowPolicy {
    version: u8,
    rules: Vec<RowRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RowRule {
    group: GroupMatch,
    min_members: u8,
    row: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum GroupMatch {
    Any,
    Ungrouped,
    Grouped,
    ActiveGroup,
    InactiveGroup,
}

impl RowPolicy {
    pub(crate) fn validate(&self) -> Result<(), SdkError> {
        if self.version != 1
            || !(1..=MAX_RULES).contains(&self.rules.len())
            || self.rules.iter().any(|r| {
                r.row >= MAX_ROW_COUNT || !(1..=MAX_RULE_MIN_MEMBERS).contains(&r.min_members)
            })
        {
            return Err(invalid("invalid row policy version, rules or bounds"));
        }
        Ok(())
    }

    /// Evaluate a fresh host event. No match, an unavailable model, or a
    /// complete assignment that cannot fit means stock, not a partial layout.
    /// The host still arbitrates the slot, grants and current native identity.
    pub fn evaluate(&self, event: &BrowserHookEvent) -> Result<Option<RowHookIntent>, HookError> {
        self.evaluate_inner(event, false)
    }

    /// Evaluate a fresh host event, allowing compressed overlap placement when
    /// a crowded row cannot fit non-overlapping minimum widths.
    pub fn evaluate_compressed(
        &self,
        event: &BrowserHookEvent,
    ) -> Result<Option<RowHookIntent>, HookError> {
        self.evaluate_inner(event, true)
    }

    fn evaluate_inner(
        &self,
        event: &BrowserHookEvent,
        allow_overlap: bool,
    ) -> Result<Option<RowHookIntent>, HookError> {
        self.validate().map_err(|_| HookError::InvalidAssignment)?;
        if !event.valid() {
            return Err(HookError::InvalidObservation);
        }
        let BrowserHookEvent::TabStripRows { model, .. } = event;
        let Some(model) = model else {
            return Ok(None);
        };
        let rows = self.assign(model);
        if rows.iter().all(|&r| r == 0) {
            return Ok(None);
        }
        let claim = if allow_overlap {
            event.claim_rows_compressed(rows)
        } else {
            event.claim_rows(rows)
        };
        match claim {
            Ok(intent) => Ok(Some(intent)),
            Err(HookError::InsufficientSpace | HookError::InvalidAssignment) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn assign(&self, model: &RowModel) -> Vec<u8> {
        let mut counts = [0u16; MAX_ROW_GROUPS + 1];
        let mut fixed = [false; MAX_ROW_GROUPS + 1];
        let mut active_group = 0;
        for &item in &model.items {
            if item.group_header() {
                continue;
            }
            let group = usize::from(item.3);
            counts[group] = counts[group].saturating_add(1);
            fixed[group] |= item.primary_only();
            if item.active() {
                active_group = item.3;
            }
        }
        model
            .items
            .iter()
            .map(|&item| {
                if item.primary_only() || item.group_header() {
                    return 0;
                }
                let group = usize::from(item.3);
                // Never split a visible native group around an immovable member.
                if group != 0 && fixed[group] {
                    return 0;
                }
                let count = if group == 0 { 1 } else { counts[group] };
                self.rules
                    .iter()
                    .find(|rule| {
                        count >= u16::from(rule.min_members) && rule.matches(item, active_group)
                    })
                    .map_or(0, |rule| rule.row)
            })
            .collect()
    }
}

impl RowRule {
    fn matches(self, item: RowMember, active_group: u8) -> bool {
        match self.group {
            GroupMatch::Any => true,
            GroupMatch::Ungrouped => item.3 == 0,
            GroupMatch::Grouped => item.3 != 0,
            GroupMatch::ActiveGroup => item.3 != 0 && item.3 == active_group,
            GroupMatch::InactiveGroup => item.3 != 0 && item.3 != active_group,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LayoutPayload {
    tab_height_px: u16,
    tab_gap_px: u16,
    #[serde(default, deserialize_with = "present")]
    row_policy: Option<RowPolicy>,
    #[serde(default, deserialize_with = "present")]
    tab_group_policy: Option<TabGroupPolicy>,
}

pub(crate) struct ValidatedLayout {
    pub layout: Layout,
    pub row_policy: Option<RowPolicy>,
    pub tab_group_policy: Option<TabGroupPolicy>,
}

impl LayoutPayload {
    pub(crate) fn validate(
        self,
        rows_declared: bool,
        tab_groups_declared: bool,
    ) -> Result<ValidatedLayout, SdkError> {
        if !(28..=48).contains(&self.tab_height_px) || self.tab_gap_px > 8 {
            return Err(invalid("layout dimensions outside provisional mock bounds"));
        }
        if let Some(policy) = &self.row_policy {
            if !rows_declared {
                return Err(invalid("rowPolicy requires ui.layout.rows"));
            }
            policy.validate()?;
        }
        if self.tab_group_policy.is_some() != tab_groups_declared {
            return Err(invalid(
                "tabGroupPolicy and ui.tab-groups must be declared together",
            ));
        }
        if let Some(policy) = &self.tab_group_policy {
            policy.validate()?;
        }
        Ok(ValidatedLayout {
            layout: Layout {
                tab_height_px: self.tab_height_px,
                tab_gap_px: self.tab_gap_px,
            },
            row_policy: self.row_policy,
            tab_group_policy: self.tab_group_policy,
        })
    }
}
