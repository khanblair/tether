use std::io::Write;

use zip::{ZipWriter, write::SimpleFileOptions};

use crate::error::ArtifactError;

pub(crate) fn xml_text(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        if is_xml_control(character) {
            continue;
        }
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            _ => output.push(character),
        }
    }
    output
}

pub(crate) fn allowed_link_target(target: &str) -> Option<&str> {
    let target = target.trim();
    let scheme = target.split_once(':')?.0;
    if matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto"
    ) {
        Some(target)
    } else {
        None
    }
}

pub(crate) fn zip_file(
    zip: &mut ZipWriter<std::io::Cursor<Vec<u8>>>,
    options: SimpleFileOptions,
    name: &str,
    content: &str,
) -> Result<(), ArtifactError> {
    zip.start_file(name, options)
        .map_err(|error| ArtifactError::Invalid(error.to_string()))?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

fn is_xml_control(character: char) -> bool {
    matches!(
        character,
        '\u{0}'..='\u{8}'
            | '\u{b}'
            | '\u{c}'
            | '\u{e}'..='\u{1f}'
            | '\u{fffe}'
            | '\u{ffff}'
    )
}
