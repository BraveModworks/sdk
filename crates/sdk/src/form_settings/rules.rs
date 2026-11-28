//! Validate type-specific schema rules and compile bounded text patterns once.
use super::{
    numeric::Grid,
    values::{hex, text_ok, Rule},
    wire::{FieldInput, Kind, Preset},
};
use crate::{invalid, SdkError};
use regex::RegexBuilder;
use std::collections::BTreeSet;

const PATTERN_SIZE_LIMIT: usize = 256 * 1024;

fn error() -> SdkError {
    invalid("invalid form setting constraints")
}

fn options(input: &FieldInput, min: usize, max: usize) -> Result<Vec<String>, SdkError> {
    let values = input.options.as_ref().ok_or_else(error)?;
    if !(min..=max).contains(&values.len())
        || values.iter().collect::<BTreeSet<_>>().len() != values.len()
        || !values.iter().all(|s| text_ok(s, 1, 120, false))
    {
        return Err(error());
    }
    Ok(values.clone())
}

fn limit(input: &FieldInput, max: usize) -> Result<usize, SdkError> {
    input
        .max
        .as_ref()
        .and_then(|n| n.as_u64())
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| (1..=max).contains(n))
        .ok_or_else(error)
}

fn optional_text(input: Option<&str>, max: usize) -> Result<(), SdkError> {
    if input.is_some_and(|s| !text_ok(s, 0, max, false)) {
        return Err(error());
    }
    Ok(())
}

fn text_rule(input: &FieldInput, multiline: bool) -> Result<Rule, SdkError> {
    let max = limit(input, if multiline { 20_000 } else { 500 })?;
    optional_text(
        input.placeholder.as_deref(),
        if multiline { 240 } else { 120 },
    )?;
    if let Some(code) = input.code.as_deref() {
        if code != "css" {
            return Err(error());
        }
        return Ok(Rule::Css { max });
    }
    let pattern = input
        .pattern
        .as_ref()
        .map(|pattern| {
            if !text_ok(pattern, 0, 200, false) {
                return Err(error());
            }
            RegexBuilder::new(&format!(r"\A(?:{pattern})\z"))
                .size_limit(PATTERN_SIZE_LIMIT)
                .dfa_size_limit(PATTERN_SIZE_LIMIT)
                .nest_limit(32)
                .build()
                .map_err(|_| error())
        })
        .transpose()?;
    Ok(Rule::Text {
        max,
        pattern,
        multiline,
    })
}

fn color(input: &FieldInput) -> Result<Rule, SdkError> {
    let presets = input.presets.as_deref().unwrap_or_default();
    if presets.len() > 8 {
        return Err(error());
    }
    let mut seen = BTreeSet::new();
    for preset in presets {
        let (label, value) = match preset {
            Preset::Hex(value) => (value, value),
            Preset::Named(preset) => (&preset.label, &preset.value),
        };
        if !text_ok(label, 1, 120, false) || !seen.insert(hex(value).ok_or_else(error)?) {
            return Err(error());
        }
    }
    Ok(Rule::Color)
}

pub(super) fn compile(input: &FieldInput) -> Result<Rule, SdkError> {
    if !input.valid_properties() || !text_ok(&input.label, 1, 120, false) {
        return Err(error());
    }
    optional_text(input.hint.as_deref(), 240)?;
    match input.kind {
        Kind::Boolean => Ok(Rule::Boolean),
        Kind::Range | Kind::Number => {
            optional_text(input.unit.as_deref(), 8)?;
            let grid = Grid::new(
                input.min.as_ref().ok_or_else(error)?,
                input.max.as_ref().ok_or_else(error)?,
                input.step.as_ref(),
                input.kind == Kind::Range,
            )
            .ok_or_else(error)?;
            Ok(Rule::Grid(grid))
        }
        Kind::Select => match (input.options.as_ref(), input.source.as_deref()) {
            (Some(_), None) => Ok(Rule::Options(options(input, 1, 100)?)),
            (None, Some("fonts")) => Ok(Rule::Font),
            _ => Err(error()),
        },
        Kind::Choice => Ok(Rule::Options(options(input, 2, 4)?)),
        Kind::Multi => {
            let options = options(input, 1, 20)?;
            let min_pick = input.min_pick.unwrap_or(0);
            if min_pick > options.len() {
                return Err(error());
            }
            Ok(Rule::Multi { options, min_pick })
        }
        Kind::Text => text_rule(input, false),
        Kind::Textarea => text_rule(input, true),
        Kind::Color => color(input),
        Kind::Shortcut => Ok(Rule::Shortcut),
        Kind::List => {
            optional_text(input.placeholder.as_deref(), 120)?;
            let max = input
                .max_items
                .filter(|n| (1..=500).contains(n))
                .ok_or_else(error)?;
            Ok(Rule::List {
                item: input.item.ok_or_else(error)?,
                max,
            })
        }
        Kind::Image => {
            let mb = input.max_mb.unwrap_or(5.0);
            if !(mb > 0.0 && mb <= 20.0) {
                return Err(error());
            }
            Ok(Rule::Image {
                max_bytes: (mb * 1024.0 * 1024.0).floor() as usize,
            })
        }
    }
}
