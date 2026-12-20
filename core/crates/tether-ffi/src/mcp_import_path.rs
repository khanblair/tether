use std::collections::HashSet;

use tether_secrets::starts_with_credential_prefix;

use super::ParsedSlot;

const MAX_URL_SECRETS: usize = 8;
const MIN_CREDENTIAL_LENGTH: usize = 20;
pub(super) fn harden_url(
    url: &str,
    slots: &mut Vec<ParsedSlot>,
    headers: &[ParsedSlot],
    env: &[ParsedSlot],
    notes: &mut Vec<String>,
) -> (String, bool) {
    let (url, query_unstored) = super::url::convert_query_keys(url, slots, headers, env, notes);
    let (url, path_unstored) = convert_path_keys(&url, slots, headers, env, notes);
    (url, query_unstored || path_unstored)
}

pub(super) fn convert_path_keys(
    url: &str,
    slots: &mut Vec<ParsedSlot>,
    headers: &[ParsedSlot],
    env: &[ParsedSlot],
    notes: &mut Vec<String>,
) -> (String, bool) {
    let query_start = url.find('?').unwrap_or(url.len());
    let path_start = authority_path_start(url, query_start);
    if path_start == query_start {
        return (url.to_owned(), false);
    }
    let mut used = used_names(slots, headers, env);
    let mut converted = false;
    let mut unstored = false;
    let path = &url[path_start..query_start];
    let path = path
        .split('/')
        .map(|segment| convert_segment(segment, slots, &mut used, &mut converted, &mut unstored))
        .collect::<Vec<_>>()
        .join("/");
    if converted {
        notes.push("key in the URL path was saved as a secret".to_owned());
    }
    (
        format!("{}{}{}", &url[..path_start], path, &url[query_start..]),
        unstored,
    )
}

fn authority_path_start(url: &str, query_start: usize) -> usize {
    let authority_start = url.find("://").map_or(0, |index| index + 3);
    url[authority_start..query_start]
        .find('/')
        .map_or(query_start, |index| authority_start + index)
}

fn used_names(slots: &[ParsedSlot], headers: &[ParsedSlot], env: &[ParsedSlot]) -> HashSet<String> {
    slots
        .iter()
        .chain(headers)
        .chain(env)
        .map(|slot| slot.name.to_ascii_lowercase())
        .collect()
}

fn convert_segment(
    segment: &str,
    slots: &mut Vec<ParsedSlot>,
    used: &mut HashSet<String>,
    converted: &mut bool,
    unstored: &mut bool,
) -> String {
    let decoded = super::url::decode_literal(segment);
    let Some(decoded) = decoded else {
        if raw_credential_segment(segment) {
            *unstored = true;
        }
        return segment.to_owned();
    };
    if !looks_like_credential(&decoded) {
        return segment.to_owned();
    }
    if slots.len() >= MAX_URL_SECRETS {
        *unstored = true;
        return segment.to_owned();
    }
    let name = path_name(used);
    slots.push(ParsedSlot {
        name: name.clone(),
        prefix: String::new(),
        variable: None,
        value: Some(decoded),
    });
    *converted = true;
    format!("${{{name}}}")
}

fn raw_credential_segment(segment: &str) -> bool {
    segment.len() >= MIN_CREDENTIAL_LENGTH && starts_with_credential_prefix(segment)
}

fn looks_like_credential(segment: &str) -> bool {
    segment.chars().count() >= MIN_CREDENTIAL_LENGTH && starts_with_credential_prefix(segment)
}

fn path_name(used: &mut HashSet<String>) -> String {
    let mut index = 0;
    loop {
        let suffix = if index == 0 {
            String::new()
        } else {
            format!("_{index}")
        };
        let name = format!("path_key{suffix}");
        if used.insert(name.clone()) {
            return name;
        }
        index += 1;
    }
}
