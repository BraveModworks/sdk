//! Synthetic, bounded row-layout capability types for offline authoring.
//! No access to native handles, browser data, or executable guest code.
use serde::{Deserialize, Serialize};

pub const MAX_ROW_ITEMS: usize = 512;
pub const MAX_ROW_GROUPS: usize = 255;
pub const MAX_ROW_COUNT: u8 = 4;
pub const PRIMARY_ONLY: u8 = 1;
pub const ACTIVE: u8 = 2;
pub const GROUP_HEADER: u8 = 4;
/// A visible group header whose native members are collapsed and absent
/// from this projection. It never stands for a guest-controllable tab.
pub const COLLAPSED_HEADER: u8 = 8;

/// Compact positional descriptor: preferred width, minimum width, flags,
/// group ordinal (zero means ungrouped). Ordinals are snapshot-local, never
/// native identifiers. The host constructs every descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowMember(pub u16, pub u16, pub u8, pub u8);

impl RowMember {
    pub fn primary_only(self) -> bool {
        self.2 & PRIMARY_ONLY != 0
    }
    pub fn active(self) -> bool {
        self.2 & ACTIVE != 0
    }
    pub fn group_header(self) -> bool {
        self.2 & GROUP_HEADER != 0
    }
    pub fn collapsed_header(self) -> bool {
        self.2 & COLLAPSED_HEADER != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowModel {
    pub width_px: u16,
    pub height_px: u16,
    pub gap_px: u8,
    pub row_gap_px: u8,
    pub items: Vec<RowMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowSnapshot {
    pub revision: u64,
    pub model: RowModel,
}

impl RowModel {
    /// Validate host-supplied synthetic topology, independent of fit. No raw
    /// browser identifiers or user data are part of the representation.
    pub fn valid(&self) -> bool {
        if !(120..=16384).contains(&self.width_px)
            || !(28..=48).contains(&self.height_px)
            || self.gap_px > 8
            || self.row_gap_px > 12
            || self.items.is_empty()
            || self.items.len() > MAX_ROW_ITEMS
        {
            return false;
        }
        let mut headers = [false; MAX_ROW_GROUPS + 1];
        let mut members = [false; MAX_ROW_GROUPS + 1];
        let mut collapsed = [false; MAX_ROW_GROUPS + 1];
        let mut active_count = 0;
        for &item in &self.items {
            let RowMember(preferred, minimum, flags, group) = item;
            if !(16..=1024).contains(&preferred)
                || !(16..=preferred).contains(&minimum)
                || flags & !(PRIMARY_ONLY | ACTIVE | GROUP_HEADER | COLLAPSED_HEADER) != 0
                || usize::from(group) > MAX_ROW_GROUPS
                || (item.primary_only() && preferred != minimum)
                || (item.collapsed_header() && !item.group_header())
            {
                return false;
            }
            if item.group_header() {
                if group == 0
                    || !item.primary_only()
                    || item.active()
                    || headers[usize::from(group)]
                {
                    return false;
                }
                headers[usize::from(group)] = true;
                collapsed[usize::from(group)] = item.collapsed_header();
            } else {
                if group != 0 {
                    members[usize::from(group)] = true;
                }
                if item.active() {
                    active_count += 1;
                }
            }
        }
        active_count <= 1
            && (1..=MAX_ROW_GROUPS).all(|i| {
                if collapsed[i] {
                    headers[i] && !members[i]
                } else {
                    headers[i] == members[i]
                }
            })
    }

    /// Guest supplies only one row ordinal for each current snapshot position.
    /// No ability to drop, duplicate, reorder or resize host items.
    pub fn assignment_rows(&self, rows: &[u8]) -> Option<u8> {
        if !self.valid() || rows.len() != self.items.len() {
            return None;
        }
        let mut occupied = [false; MAX_ROW_COUNT as usize];
        for (&row, &member) in rows.iter().zip(&self.items) {
            if row >= MAX_ROW_COUNT || (member.primary_only() && row != 0) {
                return None;
            }
            occupied[usize::from(row)] = true;
        }
        let count = occupied.iter().take_while(|&&used| used).count();
        if count == 0 || occupied[count..].iter().any(|&used| used) {
            return None;
        }
        Some(count as u8)
    }
}
