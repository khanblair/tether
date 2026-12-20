use std::fmt;

use thiserror::Error;

const MAX_HEADER_BYTES: usize = 8 * 1024;

/// A Bearer challenge from a protected resource.
#[derive(Clone, PartialEq, Eq)]
pub struct BearerChallenge {
    /// The protected resource metadata URL.
    pub resource_metadata: Option<String>,
    /// The requested scope.
    pub scope: Option<String>,
    /// The Bearer error code.
    pub error: Option<String>,
}

impl fmt::Debug for BearerChallenge {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BearerChallenge")
            .field("resource_metadata", &self.resource_metadata.is_some())
            .field("scope", &self.scope.is_some())
            .field("error", &self.error.is_some())
            .finish()
    }
}

/// Errors while parsing a WWW-Authenticate header.
#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum ChallengeError {
    /// The header exceeded the local size limit.
    #[error("WWW-Authenticate header is too large")]
    TooLarge,
}

/// Parses the first Bearer challenge in a WWW-Authenticate value.
pub(crate) fn parse_bearer_challenge(
    value: &str,
) -> Result<Option<BearerChallenge>, ChallengeError> {
    if value.len() > MAX_HEADER_BYTES {
        return Err(ChallengeError::TooLarge);
    }
    let mut parser = Parser::new(value.as_bytes());
    while let Some(scheme) = parser.next_scheme() {
        let bearer = scheme.eq_ignore_ascii_case("bearer");
        let challenge = parser.parameters();
        if bearer {
            return Ok(Some(challenge));
        }
    }
    Ok(None)
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    fn next_scheme(&mut self) -> Option<String> {
        self.skip_separators();
        let start = self.position;
        while self.position < self.bytes.len() && is_token(self.bytes[self.position]) {
            self.position += 1;
        }
        (self.position > start)
            .then(|| String::from_utf8_lossy(&self.bytes[start..self.position]).into())
    }

    #[allow(
        clippy::excessive_nesting,
        reason = "The parser keeps quoted parameter state in one bounded loop."
    )]
    fn parameters(&mut self) -> BearerChallenge {
        let mut challenge = BearerChallenge {
            resource_metadata: None,
            scope: None,
            error: None,
        };
        loop {
            self.skip_space();
            if self.position >= self.bytes.len() {
                break;
            }
            if self.bytes[self.position] == b',' {
                if !self.consume_comma_parameter(&mut challenge) {
                    break;
                }
                continue;
            }
            if !self.consume_parameter(&mut challenge) {
                self.skip_to_comma();
            }
        }
        challenge
    }

    fn consume_comma_parameter(&mut self, challenge: &mut BearerChallenge) -> bool {
        self.position += 1;
        self.skip_space();
        let start = self.position;
        while self.position < self.bytes.len() && is_token(self.bytes[self.position]) {
            self.position += 1;
        }
        let end = self.position;
        self.skip_space();
        if self.position >= self.bytes.len() || self.bytes[self.position] != b'=' {
            self.position = start;
            return false;
        }
        self.position += 1;
        self.save_parameter(challenge, &self.bytes[start..end]);
        true
    }

    fn consume_parameter(&mut self, challenge: &mut BearerChallenge) -> bool {
        let start = self.position;
        while self.position < self.bytes.len() && is_token(self.bytes[self.position]) {
            self.position += 1;
        }
        let end = self.position;
        self.skip_space();
        if start == end || self.position >= self.bytes.len() || self.bytes[self.position] != b'=' {
            return false;
        }
        self.position += 1;
        self.save_parameter(challenge, &self.bytes[start..end]);
        true
    }

    fn save_parameter(&mut self, challenge: &mut BearerChallenge, name: &[u8]) {
        let value = self.read_value();
        let name = String::from_utf8_lossy(name);
        match name.to_ascii_lowercase().as_str() {
            "resource_metadata" => challenge.resource_metadata = Some(value),
            "scope" => challenge.scope = Some(value),
            "error" => challenge.error = Some(value),
            _ => {}
        }
    }

    fn read_value(&mut self) -> String {
        self.skip_space();
        if self.position < self.bytes.len() && self.bytes[self.position] == b'"' {
            return self.read_quoted();
        }
        let start = self.position;
        while self.position < self.bytes.len()
            && !self.bytes[self.position].is_ascii_whitespace()
            && self.bytes[self.position] != b','
        {
            self.position += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.position]).into()
    }

    fn read_quoted(&mut self) -> String {
        self.position += 1;
        let mut output = Vec::new();
        while self.position < self.bytes.len() {
            let byte = self.bytes[self.position];
            self.position += 1;
            match byte {
                b'"' => break,
                b'\\' => self.read_escaped(&mut output),
                _ => output.push(byte),
            }
        }
        String::from_utf8_lossy(&output).into()
    }

    fn read_escaped(&mut self, output: &mut Vec<u8>) {
        if self.position < self.bytes.len() {
            output.push(self.bytes[self.position]);
            self.position += 1;
        }
    }

    fn skip_separators(&mut self) {
        while self.position < self.bytes.len()
            && (self.bytes[self.position].is_ascii_whitespace()
                || self.bytes[self.position] == b',')
        {
            self.position += 1;
        }
    }

    fn skip_space(&mut self) {
        while self.position < self.bytes.len() && self.bytes[self.position].is_ascii_whitespace() {
            self.position += 1;
        }
    }

    fn skip_to_comma(&mut self) {
        while self.position < self.bytes.len() && self.bytes[self.position] != b',' {
            self.position += 1;
        }
    }
}

fn is_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}
