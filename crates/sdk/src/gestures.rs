//! Declarative mouse gestures. The host captures input and runs the action.
use super::{
    actions::{BrowserAction, InputContext, WheelDirection},
    invalid,
    tab_groups::present,
    SdkError,
};
use serde::{Deserialize, Serialize};

const MAX_STROKES: usize = 16;
const MAX_TURNS: usize = 4;
const MAX_POINTS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// A path drawn while the right button is held.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    pub path: Vec<Direction>,
    pub action: BrowserAction,
}

/// Actions for holding one mouse button and clicking the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rocker {
    pub left_then_right: BrowserAction,
    pub right_then_left: BrowserAction,
}

/// Actions for scrolling while the right button is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WheelGesture {
    pub up: BrowserAction,
    pub down: BrowserAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GesturePolicy {
    pub schema_version: u32,
    /// Movement needed before a direction counts.
    pub min_stroke_px: u16,
    #[serde(
        default,
        deserialize_with = "declared_strokes",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub strokes: Vec<Stroke>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub rocker: Option<Rocker>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub wheel: Option<WheelGesture>,
}

/// Leave the field out instead of declaring an empty list.
fn declared_strokes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Stroke>, D::Error> {
    let strokes = Vec::deserialize(d)?;
    if strokes.is_empty() {
        return Err(serde::de::Error::custom("empty strokes"));
    }
    Ok(strokes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseButton {
    Left,
    Right,
}

/// One completed gesture, reported by the host after the button is released.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum GestureInput {
    /// Pointer positions in order. X grows to the right and Y grows down.
    Stroke {
        points: Vec<(i32, i32)>,
    },
    Rocker {
        held: MouseButton,
    },
    Wheel {
        direction: WheelDirection,
    },
}

impl GesturePolicy {
    pub(crate) fn validate(self) -> Result<Self, SdkError> {
        if self.schema_version != 1 || !(10..=100).contains(&self.min_stroke_px) {
            return Err(invalid("invalid gesture schema or minimum stroke"));
        }
        if self.strokes.len() > MAX_STROKES
            || (self.strokes.is_empty() && self.rocker.is_none() && self.wheel.is_none())
        {
            return Err(invalid("declare 1 to 16 strokes, a rocker or a wheel"));
        }
        for (index, stroke) in self.strokes.iter().enumerate() {
            let path = &stroke.path;
            if path.is_empty()
                || path.len() > MAX_TURNS
                || path.windows(2).any(|pair| pair[0] == pair[1])
                || self.strokes[..index]
                    .iter()
                    .any(|other| other.path == *path)
            {
                return Err(invalid(
                    "stroke paths need 1 to 4 turns, no repeated direction and no duplicate",
                ));
            }
        }
        Ok(self)
    }

    /// Match one input. `None` keeps native behavior, including the context
    /// menu for a right click that doesn't form a declared stroke.
    pub fn resolve(&self, context: InputContext, input: &GestureInput) -> Option<BrowserAction> {
        if !context.eligible() {
            return None;
        }
        match input {
            GestureInput::Stroke { points } => {
                let path = recognize(points, self.min_stroke_px)?;
                self.strokes
                    .iter()
                    .find(|stroke| stroke.path == path)
                    .map(|stroke| stroke.action)
            }
            GestureInput::Rocker { held } => self.rocker.map(|rocker| match held {
                MouseButton::Left => rocker.left_then_right,
                MouseButton::Right => rocker.right_then_left,
            }),
            GestureInput::Wheel { direction } => self.wheel.map(|wheel| match direction {
                WheelDirection::Up => wheel.up,
                WheelDirection::Down => wheel.down,
            }),
        }
    }
}

/// Reduce pointer positions to turns. A diagonal never counts as a direction,
/// so an unclear drawing matches nothing instead of the wrong action.
fn recognize(points: &[(i32, i32)], min_stroke_px: u16) -> Option<Vec<Direction>> {
    if points.len() > MAX_POINTS {
        return None;
    }
    let (first, rest) = points.split_first()?;
    let mut anchor = *first;
    let mut path = Vec::new();
    for &point in rest {
        let dx = i64::from(point.0) - i64::from(anchor.0);
        let dy = i64::from(point.1) - i64::from(anchor.1);
        let (major, minor) = (dx.abs().max(dy.abs()), dx.abs().min(dy.abs()));
        if major < i64::from(min_stroke_px) || major < 2 * minor {
            continue;
        }
        let direction = match (dx.abs() > dy.abs(), dx > 0, dy > 0) {
            (true, true, _) => Direction::Right,
            (true, false, _) => Direction::Left,
            (false, _, true) => Direction::Down,
            (false, _, false) => Direction::Up,
        };
        if path.last() != Some(&direction) {
            if path.len() == MAX_TURNS {
                return None;
            }
            path.push(direction);
        }
        anchor = point;
    }
    Some(path)
}
