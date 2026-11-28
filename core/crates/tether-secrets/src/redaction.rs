//! Redacts known key shapes and values held in the secret vault before text leaves the process.

use std::cmp::Reverse;
use std::sync::Arc;

use crate::Secret;

const MASK: &str = "[REDACTED]";
const GITHUB_MASK: &str = "***";
const PREFIXES: &[&str] = &[
    "sk-ant-",
    "sk-proj-",
    "sk-",
    "AIza",
    "ghp_",
    "github_pat_",
    "gsk_",
];
const MIN_KEY_CHARS: usize = 8;

/// Holds copies of active secret values; copies are zeroized on drop.
#[derive(Default)]
pub struct Redactor {
    values: Vec<Secret>,
}

impl Redactor {
    /// Includes a value even when its format is not recognized.
    pub fn register(&mut self, secret: &Secret) {
        if secret.expose().len() >= MIN_KEY_CHARS {
            self.values.push(Secret::new(secret.expose().to_vec()));
        }
    }

    /// Registers a GitHub token and the credential forms Git may print.
    pub fn register_github_token(&mut self, secret: &Secret) {
        self.register(secret);
        let Ok(token) = secret.expose_text() else {
            return;
        };
        self.values
            .push(Secret::from_text(&format!("x-access-token:{token}")));
        self.values.push(Secret::from_text(&base64(token)));
        self.values.push(Secret::from_text(&base64(&format!(
            "x-access-token:{token}"
        ))));
    }

    /// Returns a stream redactor that keeps a tail between output chunks.
    #[must_use]
    pub fn stream(self: &Arc<Self>) -> StreamingRedactor {
        StreamingRedactor {
            redactor: Arc::clone(self),
            pending: String::new(),
            tail_chars: self.max_value_chars().saturating_add(128),
        }
    }

    /// Replaces registered values and recognized key-shaped tokens.
    #[must_use]
    pub fn redact(&self, input: &str) -> String {
        self.redact_with_mask(input, MASK)
    }

    /// Redacts a registered GitHub token with the short process-output mask.
    #[must_use]
    pub fn redact_github(&self, input: &str) -> String {
        self.redact_with_mask(input, GITHUB_MASK)
    }

    fn redact_with_mask(&self, input: &str, mask: &str) -> String {
        let mut output = input.to_owned();
        let mut values: Vec<&str> = self
            .values
            .iter()
            .filter_map(|value| value.expose_text().ok())
            .collect();
        values.sort_by_key(|text| Reverse(text.len()));
        for text in values {
            output = output.replace(text, mask);
        }
        redact_authorization_headers(&redact_shapes(&output, mask), mask)
    }

    fn max_value_chars(&self) -> usize {
        self.values
            .iter()
            .filter_map(|value| value.expose_text().ok())
            .map(str::chars)
            .map(Iterator::count)
            .max()
            .unwrap_or(0)
    }

    fn safe_stream_split(&self, input: &str, split_chars: usize) -> usize {
        std::iter::successors(Some(split_chars), |split| {
            self.earlier_stream_split(input, *split)
                .filter(|earlier| *earlier != *split)
        })
        .last()
        .unwrap_or(split_chars)
    }

    fn earlier_stream_split(&self, input: &str, split_chars: usize) -> Option<usize> {
        let split_byte = input
            .char_indices()
            .nth(split_chars)
            .map_or(input.len(), |(index, _)| index);
        self.earlier_secret_split(input, split_byte)
            .into_iter()
            .chain(earlier_header_split(input, split_byte))
            .min()
    }

    fn earlier_secret_split(&self, input: &str, split_byte: usize) -> Option<usize> {
        let registered = self
            .values
            .iter()
            .filter_map(|value| value.expose_text().ok())
            .flat_map(|value| input.match_indices(value))
            .map(|(start, value)| (start, start + value.len()));
        let shapes = input.char_indices().filter_map(|(start, _)| {
            key_shape_length(&input[start..]).map(|length| (start, start + length))
        });
        registered
            .chain(shapes)
            .filter(|(start, end)| *start < split_byte && split_byte < *end)
            .map(|(start, _)| input[..start].chars().count())
            .min()
    }
}

fn earlier_header_split(input: &str, split_byte: usize) -> Option<usize> {
    input
        .split_inclusive('\n')
        .scan(0, |line_start, line| {
            let start = *line_start;
            *line_start += line.len();
            Some((start, line))
        })
        .filter(|(start, line)| {
            let content_end = start + line.trim_end_matches('\n').len();
            is_authorization_header(line) && *start < split_byte && split_byte < content_end
        })
        .map(|(start, _)| input[..start].chars().count())
        .min()
}

/// Redacts output without allowing a registered secret to straddle two chunks.
pub struct StreamingRedactor {
    redactor: Arc<Redactor>,
    pending: String,
    tail_chars: usize,
}

impl StreamingRedactor {
    /// Adds one output chunk and returns the safe prefix.
    pub fn push(&mut self, chunk: &str) -> String {
        self.pending.push_str(chunk);
        if self.pending.chars().count() <= self.tail_chars {
            return String::new();
        }
        let split = self.redactor.safe_stream_split(
            &self.pending,
            self.pending.chars().count() - self.tail_chars,
        );
        let byte = self
            .pending
            .char_indices()
            .nth(split)
            .map_or(self.pending.len(), |(index, _)| index);
        let prefix = self.pending[..byte].to_owned();
        self.pending = self.pending[byte..].to_owned();
        self.redactor.redact_github(&prefix)
    }

    /// Flushes the final buffered tail.
    #[must_use]
    pub fn finish(mut self) -> String {
        let pending = std::mem::take(&mut self.pending);
        self.redactor.redact_github(&pending)
    }
}

fn redact_authorization_headers(input: &str, mask: &str) -> String {
    input
        .split_inclusive('\n')
        .map(|line| redact_header_line(line, mask))
        .collect()
}

fn redact_header_line(line: &str, mask: &str) -> String {
    if !is_authorization_header(line) {
        return line.to_owned();
    }
    let newline = if line.ends_with('\n') { "\n" } else { "" };
    format!("{mask}{newline}")
}

fn is_authorization_header(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.len() >= "authorization:".len()
        && trimmed[.."authorization:".len()].eq_ignore_ascii_case("authorization:")
}

fn base64(input: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk.first().copied().unwrap_or_default();
        let second = chunk.get(1).copied().unwrap_or_default();
        let third = chunk.get(2).copied().unwrap_or_default();
        output.push(TABLE[(first >> 2) as usize] as char);
        output.push(TABLE[((first & 0x03) << 4 | second >> 4) as usize] as char);
        output.push(if chunk.len() > 1 {
            TABLE[((second & 0x0f) << 2 | third >> 6) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[(third & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    output
}

fn redact_shapes(input: &str, mask: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        let tail = &input[index..];
        if let Some(end) = key_shape_length(tail) {
            output.push_str(mask);
            index += end;
            continue;
        }
        let character = tail.chars().next().expect("index is inside input");
        output.push(character);
        index += character.len_utf8();
    }
    output
}

fn key_shape_length(tail: &str) -> Option<usize> {
    let prefix = PREFIXES.iter().find(|prefix| tail.starts_with(**prefix))?;
    let end = tail
        .char_indices()
        .take_while(|(_, character)| is_key_char(*character))
        .last()
        .map_or(0, |(offset, character)| offset + character.len_utf8());
    (end >= prefix.len() + MIN_KEY_CHARS).then_some(end)
}

fn is_key_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}
