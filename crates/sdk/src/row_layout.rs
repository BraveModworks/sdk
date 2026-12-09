//! Pure host-side geometry for explicitly assigned native UI items.
//! No tab/group policy, package loader, browser access or activation authority.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_ITEMS: usize = 512;
pub const MAX_ROWS: u8 = 4;
pub const MAX_INPUT_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowIntent {
    pub width_px: u16,
    pub height_px: u16,
    pub gap_px: u8,
    pub row_gap_px: u8,
    pub row_count: u8,
    pub items: Vec<RowItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowItem {
    /// Synthetic or host-resolved opaque ID, never a native pointer.
    pub id: u32,
    pub row: u8,
    pub preferred_width_px: u16,
    /// Equal to preferred width for a fixed-size item.
    pub min_width_px: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub id: u32,
    pub row: u8,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowPlan {
    pub height_px: u16,
    pub placements: Vec<Placement>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPlanError {
    InvalidGeometry,
    InvalidItem,
    DuplicateId,
    EmptyRow,
    InsufficientSpace,
    InvalidDocument,
}

/// A failure produces no geometry; the trusted host must keep stock layout.
/// Input order determines relative order within each assigned row.
/// Width is reduced proportionally to available shrink capacity, using
/// integer arithmetic with deterministic cumulative rounding.
pub fn plan_rows(intent: &RowIntent) -> Result<RowPlan, RowPlanError> {
    plan_rows_inner(intent, false)
}

/// Like [`plan_rows`], but when a row's minimum widths exceed `width_px`
/// (e.g., dozens or hundreds of open tabs), items are compressed evenly across
/// `[0, width_px]` with monotonic overlap instead of failing with
/// [`RowPlanError::InsufficientSpace`].
pub fn plan_rows_compressed(intent: &RowIntent) -> Result<RowPlan, RowPlanError> {
    plan_rows_inner(intent, true)
}

fn plan_crowded_row(
    members: &[&RowItem],
    available: u32,
    gap: u32,
    row: u8,
    y: u16,
    height_px: u16,
    placements: &mut Vec<Placement>,
) {
    let n = members.len();
    let widths: Vec<u32> = members
        .iter()
        .map(|i| u32::from(i.min_width_px).min(available))
        .collect();
    if n == 1 {
        placements.push(Placement {
            id: members[0].id,
            row,
            x: 0,
            y,
            width: widths[0] as u16,
            height: height_px,
        });
        return;
    }
    let mut max_x = vec![0u32; n];
    max_x[n - 1] = available - widths[n - 1];
    for i in (0..n - 1).rev() {
        max_x[i] = (available - widths[i]).min(max_x[i + 1]);
    }
    let span = max_x[n - 1];
    let prefix_sum: u32 = widths[..n - 1].iter().copied().sum();
    let mut cum = 0u32;
    let mut prev_x = 0u32;
    let mut prev_right = 0u32;
    for (i, item) in members.iter().enumerate() {
        let x = if i == 0 {
            0
        } else {
            cum += widths[i - 1];
            let nominal = if prefix_sum == 0 {
                0
            } else {
                (u64::from(span) * u64::from(cum) / u64::from(prefix_sum)) as u32
            };
            nominal
                .clamp(prev_x, max_x[i])
                .min(prev_right.saturating_add(gap))
        };
        let w = widths[i];
        placements.push(Placement {
            id: item.id,
            row,
            x: x as u16,
            y,
            width: w as u16,
            height: height_px,
        });
        prev_x = x;
        prev_right = prev_right.max(x + w);
    }
}

fn plan_rows_inner(intent: &RowIntent, allow_overlap: bool) -> Result<RowPlan, RowPlanError> {
    if !(120..=16384).contains(&intent.width_px)
        || !(24..=64).contains(&intent.height_px)
        || intent.gap_px > 8
        || intent.row_gap_px > 12
        || !(1..=MAX_ROWS).contains(&intent.row_count)
        || intent.items.is_empty()
        || intent.items.len() > MAX_ITEMS
    {
        return Err(RowPlanError::InvalidGeometry);
    }
    let mut ids = BTreeSet::new();
    for item in &intent.items {
        if item.id == 0
            || item.row >= intent.row_count
            || !(16..=1024).contains(&item.preferred_width_px)
            || !(16..=item.preferred_width_px).contains(&item.min_width_px)
        {
            return Err(RowPlanError::InvalidItem);
        }
        if !ids.insert(item.id) {
            return Err(RowPlanError::DuplicateId);
        }
    }
    let mut placements = Vec::with_capacity(intent.items.len());
    let gap = u32::from(intent.gap_px);
    for row in 0..intent.row_count {
        let members: Vec<_> = intent.items.iter().filter(|item| item.row == row).collect();
        if members.is_empty() {
            return Err(RowPlanError::EmptyRow);
        }
        let y = u16::from(row) * (intent.height_px + u16::from(intent.row_gap_px));
        let gaps = gap * (members.len() as u32 - 1);
        let preferred: u32 = members
            .iter()
            .map(|i| u32::from(i.preferred_width_px))
            .sum();
        let minimum: u32 = members.iter().map(|i| u32::from(i.min_width_px)).sum();
        let available = u32::from(intent.width_px);
        if minimum + gaps > available {
            if allow_overlap {
                plan_crowded_row(
                    &members,
                    available,
                    gap,
                    row,
                    y,
                    intent.height_px,
                    &mut placements,
                );
                continue;
            }
            return Err(RowPlanError::InsufficientSpace);
        }
        let deficit = (preferred + gaps).saturating_sub(available);
        let capacity = preferred - minimum;
        let mut consumed = 0u32;
        let mut distributed = 0u32;
        let mut x = 0u32;
        for item in members {
            consumed += u32::from(item.preferred_width_px - item.min_width_px);
            // Bounded inputs imply capacity/deficit <= 524288. Use u64 for
            // their product so even worst-case valid input cannot overflow.
            let target = if capacity == 0 {
                0
            } else {
                (u64::from(deficit) * u64::from(consumed) / u64::from(capacity)) as u32
            };
            let width = u32::from(item.preferred_width_px) - (target - distributed);
            distributed = target;
            placements.push(Placement {
                id: item.id,
                row,
                x: x as u16,
                y,
                width: width as u16,
                height: intent.height_px,
            });
            x += width + gap;
        }
        debug_assert_eq!(distributed, deficit);
        debug_assert!(x - gap <= available);
    }
    Ok(RowPlan {
        height_px: u16::from(intent.row_count) * intent.height_px
            + u16::from(intent.row_count - 1) * u16::from(intent.row_gap_px),
        placements,
    })
}

/// Development-only, bounded fixture protocol. Not a new mod package format.
pub fn plan_rows_json(input: &[u8]) -> Result<RowPlan, RowPlanError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(RowPlanError::InvalidDocument);
    }
    let intent = serde_json::from_slice(input).map_err(|_| RowPlanError::InvalidDocument)?;
    plan_rows(&intent)
}
