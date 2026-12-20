use std::collections::HashSet;
use std::fmt::Write as _;

use super::{ParsedSlot, add_variable, placeholder_name, set_problem};

const MAX_URL_SECRETS: usize = 8;
const MAX_URL_SECRET_BYTES: usize = 4096;

#[expect(clippy::excessive_nesting, reason = "ordered URL replacement")]
pub(super) fn parse_url(
    value: &str,
    slots: &mut Vec<ParsedSlot>,
    notes: &mut Vec<String>,
    problem: &mut Option<String>,
    variables: &mut Vec<String>,
) -> String {
    let (value, has_fragment) = value
        .split_once('#')
        .map_or((value, false), |(before, _)| (before, true));
    if has_fragment {
        notes.push("a part after # was removed because it is never sent".to_owned());
    }
    let mut result = String::new();
    let mut offset = 0;
    while let Some(relative) = value[offset..].find("${") {
        let start = offset + relative;
        result.push_str(&value[offset..start]);
        let Some(close) = value[start + 2..].find('}') else {
            notes.push("invalid URL placeholder".to_owned());
            set_problem(problem, "The URL has a placeholder that Tether cannot use.");
            return value.to_owned();
        };
        let close = start + 2 + close;
        match placeholder_name(&value[start + 2..close]) {
            Ok((name, ignored)) => {
                if ignored {
                    notes.push(format!("default for {name} was ignored"));
                }
                add_variable(variables, &name);
                add_url_slot(slots, &name);
                if write!(result, "${{{name}}}").is_err() {
                    return value.to_owned();
                }
            }
            Err(text) => {
                notes.push(text);
                set_problem(problem, "The URL has a placeholder that Tether cannot use.");
                result.push_str(&value[start..=close]);
            }
        }
        offset = close + 1;
    }
    result.push_str(&value[offset..]);
    result
}

fn add_url_slot(slots: &mut Vec<ParsedSlot>, name: &str) {
    if slots.iter().any(|slot| slot.name == name) {
        return;
    }
    slots.push(ParsedSlot {
        name: name.to_owned(),
        prefix: String::new(),
        variable: Some(name.to_owned()),
        value: None,
    });
}

pub(super) fn convert_query_keys(
    url: &str,
    slots: &mut Vec<ParsedSlot>,
    headers: &[ParsedSlot],
    env: &[ParsedSlot],
    notes: &mut Vec<String>,
) -> (String, bool) {
    let Some(query_start) = url.find('?') else {
        return (url.to_owned(), false);
    };
    let query_end = url[query_start + 1..]
        .find('#')
        .map_or(url.len(), |index| query_start + 1 + index);
    let query = &url[query_start + 1..query_end];
    let mut used = used_names(slots, headers, env);
    let mut state = QueryState::default();
    let query = query
        .split('&')
        .map(|part| convert_query_part(part, slots, &mut used, &mut state))
        .collect::<Vec<_>>()
        .join("&");
    if state.converted {
        notes.push("key in the URL was saved as a secret".to_owned());
    }
    let url = format!("{}?{}{}", &url[..query_start], query, &url[query_end..]);
    (url, state.unstored)
}

/// What the query pass found: a key it moved, and a key it could not move.
#[derive(Default)]
struct QueryState {
    converted: bool,
    unstored: bool,
}

fn used_names(slots: &[ParsedSlot], headers: &[ParsedSlot], env: &[ParsedSlot]) -> HashSet<String> {
    slots
        .iter()
        .chain(headers)
        .chain(env)
        .map(|slot| slot.name.to_ascii_lowercase())
        .collect()
}

fn convert_query_part(
    part: &str,
    slots: &mut Vec<ParsedSlot>,
    used: &mut HashSet<String>,
    state: &mut QueryState,
) -> String {
    let Some((name, value)) = part.split_once('=') else {
        return part.to_owned();
    };
    if value.is_empty() || value.contains("${") || !crate::mcp_import::looks_like_key(name) {
        return part.to_owned();
    }
    let decoded = if slots.len() >= MAX_URL_SECRETS {
        None
    } else {
        decode_literal(value)
    };
    let Some(value) = decoded else {
        state.unstored = true;
        return part.to_owned();
    };
    let placeholder = unique_name(&crate::mcp_import_name::decode_name(name), used);
    slots.push(ParsedSlot {
        name: placeholder.clone(),
        prefix: String::new(),
        variable: None,
        value: Some(value),
    });
    state.converted = true;
    format!("{name}=${{{placeholder}}}")
}

pub(super) fn decode_literal(value: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(value.len());
    let input = value.as_bytes();
    let mut index = 0;
    while index < input.len() {
        if let Some(byte) = percent_byte(input, index) {
            bytes.push(byte);
            index += 3;
            continue;
        }
        bytes.push(input[index]);
        index += 1;
    }
    if bytes.len() > MAX_URL_SECRET_BYTES {
        return None;
    }
    let value = String::from_utf8(bytes).ok()?;
    (!value.chars().any(char::is_control)).then_some(value)
}

fn percent_byte(input: &[u8], index: usize) -> Option<u8> {
    let bytes = input.get(index..index + 3)?;
    if bytes[0] != b'%' {
        return None;
    }
    Some(hex_digit(bytes[1])? * 16 + hex_digit(bytes[2])?)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn unique_name(source: &str, used: &mut HashSet<String>) -> String {
    let mut base = source
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    if base.is_empty() {
        base.push('_');
    }
    if base.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        base.insert(0, '_');
    }
    base.truncate(64);
    let mut candidate = base.clone();
    let mut index = 2;
    while used.contains(&candidate.to_ascii_lowercase()) {
        let suffix = format!("_{index}");
        let keep = (64 - suffix.len()).min(base.len());
        candidate = format!("{}{}", &base[..keep], suffix);
        index += 1;
    }
    used.insert(candidate.to_ascii_lowercase());
    candidate
}

#[cfg(test)]
#[path = "mcp_import_url_tests.rs"]
mod tests;
