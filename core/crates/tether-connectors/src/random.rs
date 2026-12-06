//! Secure short random values for connector protocol state.

/// Draws `length` characters from `alphabet` with the operating system's secure random source.
/// Every character is equally likely. Returns `None` when the system has no secure random source
/// or the alphabet is empty or longer than 256, so a caller fails closed and never builds a
/// guessable code or token.
pub(crate) fn random_string(length: usize, alphabet: &[u8]) -> Option<String> {
    if alphabet.is_empty() || alphabet.len() > 256 {
        return None;
    }
    let mut text = String::with_capacity(length);
    let mut buffer = [0_u8; 32];
    while text.len() < length {
        getrandom::fill(&mut buffer).ok()?;
        let room = length - text.len();
        text.extend(
            buffer
                .iter()
                .filter_map(|byte| pick_index(*byte, alphabet.len()))
                .map(|index| char::from(alphabet[index]))
                .take(room),
        );
    }
    Some(text)
}

/// Maps one random byte to an alphabet index, or `None` for a byte that is thrown away. A byte at
/// or above the largest whole multiple of `alphabet_len` is discarded, because keeping it would
/// make the first few characters more likely than the rest.
pub(crate) fn pick_index(byte: u8, alphabet_len: usize) -> Option<usize> {
    let limit = 256 - 256 % alphabet_len;
    let value = usize::from(byte);
    (value < limit).then_some(value % alphabet_len)
}
