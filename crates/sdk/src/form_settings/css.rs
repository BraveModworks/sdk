//! Closed CSS declaration grammar for stored preview data only.
//!
//! Never interpret these strings as a stylesheet or attach them to a browser
//! surface. Rendering requires separate host-owned typed projection and review.
use super::values::hex;
use std::collections::BTreeSet;

const MAX_DECLARATIONS: usize = 16;

fn pixels(value: &str, min: u16, max: u16) -> bool {
    if value == "0" {
        return min == 0;
    }
    let Some(digits) = value.strip_suffix("px") else {
        return false;
    };
    (1..=3).contains(&digits.len())
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && digits
            .parse::<u16>()
            .is_ok_and(|number| (min..=max).contains(&number))
}

fn valid_value(property: &str, value: &str) -> bool {
    match property {
        "color" | "border-color" => hex(value).is_some(),
        "background-color" => hex(value).is_some() || value == "transparent",
        "font-size" => pixels(value, 8, 96),
        "line-height" => pixels(value, 8, 160),
        "padding" | "margin" | "border-radius" => pixels(value, 0, 64),
        "border-width" => pixels(value, 0, 8),
        "font-weight" => {
            matches!(value, "normal" | "bold")
                || matches!(value.as_bytes(), [b'1'..=b'9', b'0', b'0'])
        }
        "font-style" => matches!(value, "normal" | "italic"),
        "text-align" => matches!(value, "start" | "end" | "left" | "right" | "center"),
        "border-style" => matches!(value, "none" | "solid" | "dashed" | "dotted"),
        _ => false,
    }
}

/// Parse the entire declaration list. Only known properties and literal
/// values are admitted; selectors, escapes, functions, comments, variables,
/// at-rules, and arbitrary tokens are outside the grammar.
pub(super) fn valid(input: &str) -> bool {
    if !input
        .bytes()
        .all(|byte| byte.is_ascii_graphic() || matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return false;
    }
    let input = input.trim();
    if input.is_empty() {
        return true;
    }
    let input = input.strip_suffix(';').unwrap_or(input);
    let mut properties = BTreeSet::new();
    for declaration in input.split(';') {
        let Some((property, value)) = declaration.split_once(':') else {
            return false;
        };
        let property = property.trim();
        if !valid_value(property, value.trim())
            || !properties.insert(property)
            || properties.len() > MAX_DECLARATIONS
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::valid;

    #[test]
    fn admits_only_bounded_literal_declarations() {
        for input in [
            "",
            "color: #abcdef",
            "color: #ABCDEF;\nbackground-color: transparent; font-size: 18px;",
            "padding: 0; margin: 64px; border-radius: 8px",
            "font-weight: 600; font-style: italic; line-height: 24px",
            "border-width: 2px; border-style: dashed; text-align: center",
        ] {
            assert!(valid(input), "valid declaration rejected: {input}");
        }
    }

    #[test]
    fn rejects_unsupported_and_ambiguous_syntax() {
        for input in [
            ";",
            "color: #FFFFFF;;",
            "color: #FFFFFF; color: #000000",
            "COLOR: #FFFFFF",
            "color: red",
            "color: #FFF",
            "font-size: 97px",
            "font-size: 7px",
            "font-size: +12px",
            "font-size: 12.5px",
            "padding: -2px",
            "padding: 2px 4px",
            "border-width: 9px",
            "color: #FFFFFF !important",
            ".mod { color: #FFFFFF; }",
            "@import 'https://example.test/style.css';",
            "background-image: url(https://example.test/p.png)",
            "background-color: url(file:///private.png)",
            "color: var(--secret)",
            "color: #FFFFFF; --custom: #000000",
            "color: #FFFFFF; /* ignored? */",
            "c\\6flor: #FFFFFF",
            "color: #FFFFFF</textarea>",
            "color: #FFFFFF\u{000B}",
            "color: #FFFFFF\u{00A0}",
        ] {
            assert!(!valid(input), "invalid declaration accepted: {input}");
        }
    }
}
