use std::collections::HashMap;

use crate::transport::{McpError, invalid};

pub(crate) fn redact_url(url: &str) -> String {
    let template = replace_placeholders_for_debug(url);
    reqwest::Url::parse(&template).map_or_else(
        |_| "<invalid>".to_owned(),
        |parsed| {
            let host = parsed.host_str().map_or("<none>", |host| host);
            let port = parsed
                .port()
                .map_or(String::new(), |port| format!(":{port}"));
            format!("{}://{host}{port}", parsed.scheme())
        },
    )
}

fn replace_placeholders_for_debug(url: &str) -> String {
    let mut output = url.to_owned();
    let mut cursor = 0;
    while let Some(start) = output[cursor..].find("${") {
        let start = cursor + start;
        let Some(relative_close) = output[start + 2..].find('}') else {
            break;
        };
        let close = start + 2 + relative_close;
        output.replace_range(start..=close, "x");
        cursor = start + 1;
    }
    output
}

pub(crate) fn fill_url(
    server: &str,
    template: &str,
    values: &HashMap<&str, String>,
) -> Result<String, McpError> {
    let scheme_end = template.find("://").unwrap_or(0);
    let authority_start = template.find("://").map_or(0, |index| index + 3);
    let authority_end = template[authority_start..]
        .find(['/', '?', '#'])
        .map_or(template.len(), |index| authority_start + index);
    let mut output = String::with_capacity(template.len());
    let mut cursor = 0;
    let mut names: Vec<&str> = Vec::new();
    while let Some(relative) = template[cursor..].find("${") {
        let start = cursor + relative;
        output.push_str(&template[cursor..start]);
        let close = template[start + 2..]
            .find('}')
            .map_or(usize::MAX, |index| start + 2 + index);
        if close == usize::MAX {
            return Err(invalid(server, "URL"));
        }
        let name = &template[start + 2..close];
        if !valid_placeholder_name(name)
            || start < scheme_end
            || (authority_start..authority_end).contains(&start)
            || (names.len() == 8 && !names.contains(&name))
        {
            return Err(invalid(server, "URL"));
        }
        let value = values.get(name).ok_or_else(|| invalid(server, "URL"))?;
        output.push_str(&percent_encode(value.as_bytes()));
        cursor = close + 1;
        if !names.contains(&name) {
            names.push(name);
        }
    }
    output.push_str(&template[cursor..]);
    Ok(output)
}

fn valid_placeholder_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 64
        && bytes
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn percent_encode(bytes: &[u8]) -> String {
    let mut encoded = String::new();
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(*byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(b"0123456789ABCDEF"[usize::from(*byte >> 4)]));
            encoded.push(char::from(b"0123456789ABCDEF"[usize::from(*byte & 0x0f)]));
        }
    }
    encoded
}
