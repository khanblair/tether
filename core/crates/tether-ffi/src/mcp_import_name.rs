//! Percent-decoding of query names for the MCP import.

/// Decodes percent escapes in a name. A bad escape stays as it is.
pub(crate) fn decode_name(name: &str) -> String {
    let input = name.as_bytes();
    let mut bytes = Vec::with_capacity(input.len());
    let mut index = 0;
    while index < input.len() {
        if let Some(byte) = escaped_byte(input, index) {
            bytes.push(byte);
            index += 3;
        } else {
            bytes.push(input[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn escaped_byte(input: &[u8], index: usize) -> Option<u8> {
    let part = input.get(index..index + 3)?;
    if part[0] != b'%' {
        return None;
    }
    let high = char::from(part[1]).to_digit(16)?;
    let low = char::from(part[2]).to_digit(16)?;
    u8::try_from(high * 16 + low).ok()
}
