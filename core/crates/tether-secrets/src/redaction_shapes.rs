use crate::credential_prefixes::PREFIXES;

/// Google OAuth access (`ya29.`) and refresh (`1//`) token prefixes. They are kept here and not in
/// the shared prefix list, because the memory and skill scans include that list as it is.
const OAUTH_PREFIXES: &[&str] = &["ya29.", "1//"];

const MIN_KEY_CHARS: usize = 8;
pub(crate) const MIN_VALUE_CHARS: usize = 4;
pub(crate) const STREAM_TAIL_CHARS: usize = 256;

const HEADER_NAMES: &[&str] = &[
    "Authorization",
    "Proxy-Authorization",
    "x-api-key",
    "Cookie",
    "Set-Cookie",
];

pub(crate) fn redact_shapes(input: &str, mask: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        let end = shape_length(input, index);
        if let Some(end) = end {
            output.push_str(mask);
            index += end;
            continue;
        }
        let tail = &input[index..];
        let Some(character) = tail.chars().next() else {
            break;
        };
        output.push(character);
        index += character.len_utf8();
    }
    output
}

pub(crate) fn shape_length(input: &str, start: usize) -> Option<usize> {
    let tail = &input[start..];
    key_shape_length(tail)
        .or_else(|| oauth_token_length(tail))
        .or_else(|| telegram_token_length(input, start))
        .or_else(|| discord_token_length(input, start))
}

pub(crate) fn redact_headers(input: &str, mask: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        if let Some(range) = header_replacement_range(input, index) {
            output.truncate(output.len() - (index - range.start));
            output.push_str(mask);
            index = range.end;
            continue;
        }
        let tail = &input[index..];
        let Some(character) = tail.chars().next() else {
            break;
        };
        output.push(character);
        index += character.len_utf8();
    }
    output
}

fn header_replacement_range(input: &str, index: usize) -> Option<ByteRange> {
    let range = header_range_at(input, index)?;
    let leading_spaces = range.start < index
        && input[range.start..index]
            .trim_matches([' ', '\t'])
            .is_empty();
    (range.start == index || (leading_spaces && range.end > index)).then_some(range)
}

pub(crate) fn earlier_header_split(input: &str, split_byte: usize) -> Option<usize> {
    input.char_indices().find_map(|(index, _)| {
        let range = header_range_at(input, index)?;
        let stream_start = input
            .as_bytes()
            .get(range.start.wrapping_sub(1))
            .filter(|byte| matches!(byte, b'\'' | b'"'))
            .map_or(range.start, |_| range.start - 1);
        (stream_start < split_byte && split_byte < range.end)
            .then(|| input[..stream_start].chars().count())
    })
}

pub(crate) fn earlier_url_split(input: &str, split_byte: usize) -> Option<usize> {
    let mut cursor = 0;
    while let Some(range) = url_credential_range(input, cursor) {
        // Hold the text back from its `://`, because the mask needs it to see the URL again.
        let hold = range.start - "://".len();
        if hold < split_byte && split_byte < range.end {
            return Some(input[..hold].chars().count());
        }
        cursor = range.end;
    }
    None
}

pub(crate) fn redact_url_credentials(input: &str, mask: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(range) = url_credential_range(input, cursor) {
        output.push_str(&input[cursor..range.start]);
        output.push_str(mask);
        output.push('@');
        cursor = range.end;
    }
    output.push_str(&input[cursor..]);
    output
}

fn key_shape_length(tail: &str) -> Option<usize> {
    let prefix = PREFIXES.iter().find(|prefix| tail.starts_with(**prefix))?;
    let end = token_end(tail, is_key_char);
    let minimum = if matches!(*prefix, "AKIA" | "ASIA") {
        prefix.len() + 16
    } else {
        prefix.len() + MIN_KEY_CHARS
    };
    (end >= minimum).then_some(end)
}

fn oauth_token_length(tail: &str) -> Option<usize> {
    OAUTH_PREFIXES
        .iter()
        .find(|prefix| tail.starts_with(**prefix))
        .and_then(|prefix| {
            let end = token_end(tail, is_oauth_char);
            (end >= prefix.len() + MIN_KEY_CHARS).then_some(end)
        })
}

fn telegram_token_length(input: &str, start: usize) -> Option<usize> {
    if !is_token_boundary(input, start) {
        return None;
    }
    let tail = &input[start..];
    let digit_end = tail.bytes().take_while(u8::is_ascii_digit).count();
    if digit_end == 0 || tail.as_bytes().get(digit_end) != Some(&b':') {
        return None;
    }
    let payload_start = digit_end + 1;
    let payload = &tail[payload_start..];
    let payload_len = payload
        .bytes()
        .take_while(|byte| is_base64url(*byte))
        .count();
    if payload_len != 35
        || payload
            .as_bytes()
            .get(payload_len)
            .is_some_and(|byte| is_base64url(*byte))
    {
        return None;
    }
    Some(payload_start + payload_len)
}

fn discord_token_length(input: &str, start: usize) -> Option<usize> {
    if !is_token_boundary(input, start)
        || !matches!(input.as_bytes().get(start), Some(b'M' | b'N' | b'O'))
    {
        return None;
    }
    let tail = &input[start..];
    let mut parts = [0; 3];
    let mut part = 0;
    for byte in tail.bytes() {
        if is_base64url(byte) {
            parts[part] += 1;
        } else if byte == b'.' && part < 2 && parts[part] > 0 {
            part += 1;
        } else {
            break;
        }
    }
    let length = parts.iter().sum::<usize>() + 2;
    let valid = part == 2
        && parts.iter().all(|length| *length > 0)
        && length >= 50
        && tail
            .as_bytes()
            .get(length)
            .is_none_or(|byte| !is_base64url(*byte) && *byte != b'.');
    valid.then_some(length)
}

fn token_end(tail: &str, allowed: fn(u8) -> bool) -> usize {
    tail.bytes().take_while(|byte| allowed(*byte)).count()
}

fn is_key_char(character: u8) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, b'_' | b'-')
}

fn is_oauth_char(character: u8) -> bool {
    is_key_char(character) || matches!(character, b'.' | b'/')
}

fn is_base64url(character: u8) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, b'_' | b'-')
}

fn is_token_boundary(input: &str, start: usize) -> bool {
    input[..start]
        .bytes()
        .next_back()
        .is_none_or(|character| !is_base64url(character))
}

#[derive(Clone, Copy)]
struct ByteRange {
    start: usize,
    end: usize,
}

fn header_range_at(input: &str, index: usize) -> Option<ByteRange> {
    let range = header_match(input, index)?;
    (range.start == index).then_some(range)
}

fn header_match(input: &str, start: usize) -> Option<ByteRange> {
    let name = HEADER_NAMES
        .iter()
        .find(|name| input[start..].starts_with_case(name))?;
    let name_end = start + name.len();
    if input.as_bytes().get(name_end) != Some(&b':') || !header_boundary(input, start) {
        return None;
    }
    let content_end = line_content_end(input, name_end);
    let value_start = skip_spaces(input, name_end + 1, content_end);
    if value_start >= content_end || !header_value_is_present(input, value_start, content_end) {
        return None;
    }
    let line_start = input[..start].trim_end_matches([' ', '\t']).len();
    let at_line_start = line_start == 0
        || input
            .as_bytes()
            .get(line_start - 1)
            .is_some_and(|byte| *byte == b'\n');
    if at_line_start {
        return Some(ByteRange {
            start: line_start,
            end: content_end,
        });
    }
    let end = header_value_end(input, value_start, content_end, start, name);
    Some(ByteRange { start, end })
}

fn line_content_end(input: &str, start: usize) -> usize {
    let line_end = input[start..]
        .find('\n')
        .map_or(input.len(), |offset| start + offset);
    if input.as_bytes().get(line_end.saturating_sub(1)) == Some(&b'\r') {
        line_end - 1
    } else {
        line_end
    }
}

fn header_boundary(input: &str, start: usize) -> bool {
    input[..start].bytes().next_back().is_none_or(|character| {
        !character.is_ascii_alphanumeric() && character != b'_' && character != b'-'
    })
}

fn skip_spaces(input: &str, mut start: usize, end: usize) -> usize {
    while start < end && matches!(input.as_bytes()[start], b' ' | b'\t') {
        start += 1;
    }
    start
}

fn header_value_is_present(input: &str, start: usize, end: usize) -> bool {
    let value = &input[start..end];
    !(value.is_empty()
        || matches!(value.as_bytes().first(), Some(b'\'' | b'"'))
        || value.eq_ignore_ascii_case("Bearer")
        || value.eq_ignore_ascii_case("Basic"))
}

/// Where a header that is not at the start of a line stops. A quoted header stops at its closing
/// quote. An unquoted `x-api-key` stops at the first space. Any other header (a scheme and a
/// token, or a list of cookies) runs to the end of the line, because the value has spaces.
fn header_value_end(
    input: &str,
    start: usize,
    line_end: usize,
    header_start: usize,
    name: &str,
) -> usize {
    if let Some(quote) = input
        .as_bytes()
        .get(header_start.wrapping_sub(1))
        .copied()
        .filter(|byte| matches!(byte, b'\'' | b'"'))
    {
        return input[start..line_end]
            .find(char::from(quote))
            .map_or(line_end, |offset| start + offset);
    }
    if name.eq_ignore_ascii_case("x-api-key") {
        return input[start..line_end]
            .find(char::is_whitespace)
            .map_or(line_end, |offset| start + offset);
    }
    line_end
}

/// The shortest user part, with no password, that counts as a token (`https://TOKEN@host`). A
/// short name such as `git` in `ssh://git@host` is not a secret.
const MIN_BARE_USER_CHARS: usize = 8;

/// The user and password part of the next URL at or after `cursor` that has one. Only the
/// authority is read (up to the first `/`, `?`, or `#`), so an `@` in a path, such as the npm
/// scope in `https://registry.npmjs.org/@types/node`, is left alone.
fn url_credential_range(input: &str, mut cursor: usize) -> Option<ByteRange> {
    while let Some(offset) = input[cursor..].find("://") {
        let scheme_end = cursor + offset + 3;
        let authority_end = input[scheme_end..]
            .find(|character: char| {
                character.is_whitespace() || matches!(character, '/' | '?' | '#')
            })
            .map_or(input.len(), |end| scheme_end + end);
        let user_end = input[scheme_end..authority_end]
            .rfind('@')
            .map(|at| scheme_end + at);
        if let Some(end) = user_end.filter(|end| is_credential(&input[scheme_end..*end])) {
            return Some(ByteRange {
                start: scheme_end,
                end: end + 1,
            });
        }
        cursor = authority_end;
    }
    None
}

fn is_credential(user: &str) -> bool {
    user.contains(':') || user.chars().count() >= MIN_BARE_USER_CHARS
}

trait StartsWithCase {
    fn starts_with_case(&self, prefix: &str) -> bool;
}

impl StartsWithCase for str {
    fn starts_with_case(&self, prefix: &str) -> bool {
        self.get(..prefix.len())
            .is_some_and(|value| value.eq_ignore_ascii_case(prefix))
    }
}
