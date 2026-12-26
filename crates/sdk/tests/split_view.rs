#[path = "support/interaction.rs"]
mod interaction;

use bms_sdk::{
    project::ProjectKind,
    split_view::{SplitArea, SplitLayout, SplitViewPolicy, Tile},
};
use interaction::Example;
use serde_json::json;

const EXAMPLE: Example = Example {
    folder: "split-tiles",
    kind: ProjectKind::SplitView,
};

fn policy(layout: SplitLayout) -> SplitViewPolicy {
    SplitViewPolicy {
        layout,
        ..*EXAMPLE.package().split_view().unwrap()
    }
}

fn area(width_px: u16, height_px: u16) -> SplitArea {
    SplitArea {
        width_px,
        height_px,
    }
}

#[test]
fn policy_rejects_unsupported_counts_and_sizes() {
    assert!(EXAMPLE.accepts(&EXAMPLE.policy()));
    EXAMPLE.assert_rejects(&[
        ("/schemaVersion", json!(2)),
        ("/layout", json!("spiral")),
        ("/maxTabs", json!(2)),
        ("/maxTabs", json!(5)),
        ("/gapPx", json!(17)),
        ("/minTileWidthPx", json!(199)),
        ("/minTileWidthPx", json!(801)),
        ("/minTileHeightPx", json!(159)),
        ("/minTileHeightPx", json!(601)),
        ("/swapByDrag", json!(null)),
        ("/hideAddress", json!(true)),
    ]);
}

#[test]
fn tiles_cover_the_area_exactly_without_overlap() {
    for layout in [SplitLayout::Columns, SplitLayout::Rows, SplitLayout::Grid] {
        for tabs in 3..=4 {
            for (width, height) in [(1920, 1081), (1707, 933), (2559, 1439)] {
                let policy = policy(layout);
                let tiles = policy.plan(area(width, height), tabs).unwrap();
                assert_eq!(tiles.len(), usize::from(tabs));
                let right = tiles.iter().map(|t| t.x_px + t.width_px).max();
                let bottom = tiles.iter().map(|t| t.y_px + t.height_px).max();
                assert_eq!((right, bottom), (Some(width), Some(height)));
                for (index, a) in tiles.iter().enumerate() {
                    for b in &tiles[index + 1..] {
                        assert!(separated(a, b, policy.gap_px), "{layout:?} {a:?} {b:?}");
                    }
                }
            }
        }
    }
}

fn separated(a: &Tile, b: &Tile, gap: u16) -> bool {
    a.x_px + a.width_px + gap <= b.x_px
        || b.x_px + b.width_px + gap <= a.x_px
        || a.y_px + a.height_px + gap <= b.y_px
        || b.y_px + b.height_px + gap <= a.y_px
}

#[test]
fn small_windows_and_uncovered_counts_keep_the_native_split_view() {
    let columns = policy(SplitLayout::Columns);
    assert!(columns.plan(area(3 * 320 + 2 * 4, 200), 3).is_some());
    assert!(columns.plan(area(3 * 320 + 2 * 4 - 1, 200), 3).is_none());
    assert!(columns.plan(area(1920, 199), 3).is_none());
    for tabs in [0, 1, 2, 5, u8::MAX] {
        assert!(columns.plan(area(1920, 1080), tabs).is_none(), "{tabs}");
    }
    let three = SplitViewPolicy {
        max_tabs: 3,
        ..columns
    };
    assert!(three.plan(area(1920, 1080), 4).is_none());
    for size in [area(0, 0), area(3, 3), area(u16::MAX, u16::MAX)] {
        assert!(columns.plan(size, 4).is_none());
    }
}

#[test]
fn swapping_moves_two_tiles_and_nothing_else() {
    let mut policy = policy(SplitLayout::Grid);
    assert_eq!(policy.swap(4, 0, 3), Some(vec![3, 1, 2, 0]));
    assert_eq!(policy.swap(3, 2, 1), Some(vec![0, 2, 1]));
    for (tabs, from, to) in [(4, 1, 1), (3, 0, 3), (3, 3, 0), (2, 0, 1), (5, 0, 1)] {
        assert_eq!(policy.swap(tabs, from, to), None);
    }
    policy.swap_by_drag = false;
    assert_eq!(policy.swap(4, 0, 3), None);
}

#[test]
fn fixture_checks_every_declared_result() {
    EXAMPLE.assert_fixture_is_strict("tiles");
    EXAMPLE.assert_fixture_is_strict("order");
}
