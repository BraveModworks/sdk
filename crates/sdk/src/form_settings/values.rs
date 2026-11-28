//! Pure normalization; no filesystem, browser, or executable content access.
use super::{numeric::Grid, wire::ListItem};
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug)]
pub(super) enum Rule {
    Boolean,
    Grid(Grid),
    Options(Vec<String>),
    Font,
    Multi {
        options: Vec<String>,
        min_pick: usize,
    },
    Text {
        max: usize,
        pattern: Option<Regex>,
        multiline: bool,
    },
    Css {
        max: usize,
    },
    Color,
    Shortcut,
    List {
        item: ListItem,
        max: usize,
    },
    Image,
}

pub(super) fn text_ok(s: &str, min: usize, max: usize, multiline: bool) -> bool {
    (min..=max).contains(&s.chars().count())
        && s.chars()
            .all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\r' | '\t')))
}

pub(super) fn hex(s: &str) -> Option<String> {
    (s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
        .then(|| s.to_ascii_uppercase())
}

fn string_list(value: &Value, max: usize) -> Option<Vec<&str>> {
    let array = value.as_array()?;
    if array.len() > max {
        return None;
    }
    array.iter().map(Value::as_str).collect()
}

fn unique(items: &[&str]) -> bool {
    items.iter().collect::<BTreeSet<_>>().len() == items.len()
}

fn site(s: &str) -> bool {
    let Some((prefix, tld)) = s.rsplit_once('.') else {
        return false;
    };
    tld.len() >= 2
        && tld.bytes().all(|c| c.is_ascii_lowercase())
        && prefix.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn normalize_list(value: &Value, item: ListItem, max: usize) -> Option<Value> {
    let input = string_list(value, max)?;
    let mut output = Vec::with_capacity(input.len());
    let mut seen = BTreeSet::new();
    for raw in input {
        let s = match item {
            ListItem::Site => raw.trim().to_ascii_lowercase(),
            ListItem::Text => raw.trim().to_owned(),
        };
        if !text_ok(&s, 1, 253, false)
            || (item == ListItem::Site && !site(&s))
            || !seen.insert(s.clone())
        {
            return None;
        }
        output.push(s);
    }
    Some(Value::from(output))
}

fn shortcut_key(key: &str) -> bool {
    if key.len() == 1 {
        return key
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    }
    if let Some(number) = key.strip_prefix('F') {
        if let Ok(n) = number.parse::<u8>() {
            return (1..=24).contains(&n) && number == n.to_string();
        }
    }
    matches!(
        key,
        "ArrowUp"
            | "ArrowDown"
            | "ArrowLeft"
            | "ArrowRight"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
            | "Insert"
            | "Delete"
            | "Backspace"
            | "Enter"
            | "Space"
    )
}

fn normalize_shortcut(value: &Value) -> Option<Value> {
    if value.is_null() {
        return Some(Value::Null);
    }
    let keys = string_list(value, 4)?;
    let (key, modifiers) = keys.split_last()?;
    if modifiers.is_empty() || !shortcut_key(key) {
        return None;
    }
    let order = ["Ctrl", "Alt", "Shift"];
    let indices: Vec<_> = modifiers
        .iter()
        .map(|m| order.iter().position(|known| known == m))
        .collect::<Option<_>>()?;
    if !indices.windows(2).all(|pair| pair[0] < pair[1]) {
        return None;
    }
    // Only a baseline authoring check. The installed Brave accelerator table
    // and actual user consent are required before any live registration.
    let reserved = [
        "Ctrl+T",
        "Ctrl+W",
        "Ctrl+L",
        "Ctrl+N",
        "Ctrl+Shift+N",
        "Ctrl+R",
        "Ctrl+F",
        "Ctrl+D",
        "Ctrl+H",
    ];
    if reserved.contains(&keys.join("+").as_str()) {
        return None;
    }
    Some(value.clone())
}

impl Rule {
    pub fn normalize(&self, value: &Value) -> Option<Value> {
        match self {
            Self::Boolean => value.as_bool().map(Value::Bool),
            Self::Grid(grid) => grid.normalize(value),
            Self::Options(options) => value
                .as_str()
                .filter(|s| options.iter().any(|option| option == *s))
                .map(Value::from),
            Self::Font => value
                .as_str()
                .filter(|s| text_ok(s, 1, 120, false))
                .map(Value::from),
            Self::Multi { options, min_pick } => {
                let selected = string_list(value, options.len())?;
                (selected.len() >= *min_pick
                    && unique(&selected)
                    && selected
                        .iter()
                        .all(|s| options.iter().any(|option| option == *s)))
                .then(|| value.clone())
            }
            Self::Text {
                max,
                pattern,
                multiline,
            } => {
                let s = value.as_str()?;
                (text_ok(s, 0, *max, *multiline)
                    && pattern.as_ref().is_none_or(|regex| regex.is_match(s)))
                .then(|| Value::from(s))
            }
            // Nonempty CSS must wait for an independently reviewed parser,
            // URL/storage policy and eligible native/page surface. Do not use
            // a regular expression blacklist or claim it makes CSS safe.
            Self::Css { max } => value
                .as_str()
                .filter(|s| text_ok(s, 0, *max, true) && s.is_empty())
                .map(Value::from),
            Self::Color => hex(value.as_str()?).map(Value::from),
            Self::Shortcut => normalize_shortcut(value),
            Self::List { item, max } => normalize_list(value, *item, *max),
            // No paths supplied by authors or a webview are accepted. A
            // trusted image picker/storage boundary is a separate increment.
            Self::Image => value.is_null().then_some(Value::Null),
        }
    }
}
