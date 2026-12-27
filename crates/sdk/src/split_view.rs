//! Declarative tiling for three or four tabs. The browser keeps its own
//! two-tab split view, tab ownership and per-tab security UI.
use super::{invalid, SdkError};
use serde::{Deserialize, Serialize};

/// Brave's own split view handles two tabs, so a policy starts at three.
const MIN_TABS: u8 = 3;
const MAX_TABS: u8 = 4;
const MAX_AREA_PX: u16 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitLayout {
    Columns,
    Rows,
    /// Two rows of two. With three tabs, the last one fills the second row.
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SplitViewPolicy {
    pub schema_version: u32,
    pub layout: SplitLayout,
    pub max_tabs: u8,
    pub gap_px: u16,
    pub min_tile_width_px: u16,
    pub min_tile_height_px: u16,
    /// Dropping one tile on another swaps them.
    #[serde(default)]
    pub swap_by_drag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SplitArea {
    pub width_px: u16,
    pub height_px: u16,
}

/// A tile inside the page area, in the order of the split tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tile {
    pub x_px: u16,
    pub y_px: u16,
    pub width_px: u16,
    pub height_px: u16,
}

impl SplitViewPolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1
            || !(MIN_TABS..=MAX_TABS).contains(&self.max_tabs)
            || self.gap_px > 16
            || !(200..=800).contains(&self.min_tile_width_px)
            || !(160..=600).contains(&self.min_tile_height_px)
        {
            return Err(invalid("invalid split view schema, tab count or tile size"));
        }
        Ok(self)
    }

    fn supports(&self, tabs: u8) -> bool {
        (MIN_TABS..=self.max_tabs).contains(&tabs)
    }

    /// Tiles that fill the page area. `None` keeps the native split view when
    /// the count isn't covered or a tile would be smaller than the minimum.
    pub fn plan(&self, area: SplitArea, tabs: u8) -> Option<Vec<Tile>> {
        if !self.supports(tabs) || area.width_px > MAX_AREA_PX || area.height_px > MAX_AREA_PX {
            return None;
        }
        let columns_per_row: Vec<u16> = match self.layout {
            SplitLayout::Columns => vec![u16::from(tabs)],
            SplitLayout::Rows => vec![1; usize::from(tabs)],
            SplitLayout::Grid => vec![2, u16::from(tabs) - 2],
        };
        let rows = divide(area.height_px, columns_per_row.len() as u16, self.gap_px)?;
        let mut tiles = Vec::with_capacity(usize::from(tabs));
        for ((y_px, height_px), columns) in rows.into_iter().zip(columns_per_row) {
            for (x_px, width_px) in divide(area.width_px, columns, self.gap_px)? {
                if width_px < self.min_tile_width_px || height_px < self.min_tile_height_px {
                    return None;
                }
                tiles.push(Tile {
                    x_px,
                    y_px,
                    width_px,
                    height_px,
                });
            }
        }
        Some(tiles)
    }

    /// Tile positions after dropping `from` on `to`. Each entry is the old
    /// position of the tab that moves there. `None` keeps the current order.
    pub fn swap(&self, tabs: u8, from: u8, to: u8) -> Option<Vec<u8>> {
        if !self.swap_by_drag || !self.supports(tabs) || from == to || from.max(to) >= tabs {
            return None;
        }
        let mut order: Vec<u8> = (0..tabs).collect();
        order.swap(usize::from(from), usize::from(to));
        Some(order)
    }
}

/// Split a length into parts that cover it exactly. Spare pixels go to the
/// first parts.
fn divide(length_px: u16, parts: u16, gap_px: u16) -> Option<Vec<(u16, u16)>> {
    let usable = length_px.checked_sub(gap_px.checked_mul(parts.checked_sub(1)?)?)?;
    let (size, spare) = (usable / parts, usable % parts);
    let mut offset = 0;
    Some(
        (0..parts)
            .map(|index| {
                let part = (offset, size + u16::from(index < spare));
                offset += part.1 + gap_px;
                part
            })
            .collect(),
    )
}
