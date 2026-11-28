//! Parses `.git/config` the way the checks in `git_config.rs` need it.
//!
//! The parser fails closed. Real Git treats a backslash differently from a
//! simple line join, so any line that ends in a backslash is refused rather
//! than joined. That keeps the parser and Git in agreement about which key
//! and value exist.

const BACKSLASH_REFUSAL: &str = "git_auth refused a line that ends with a backslash in .git/config. Remove it, or run the command without git_auth.";
const NUL_REFUSAL: &str = "git_auth refused .git/config because it contains a NUL byte. Remove it, or run the command without git_auth.";
const CR_REFUSAL: &str = "git_auth refused .git/config because it contains a lone carriage return. Remove it, or run the command without git_auth.";

#[derive(Default)]
pub(super) struct ParsedConfig {
    pub(super) remotes: Vec<Remote>,
    /// Names of every `[remote "<name>"]` section, even one with no `url`.
    pub(super) remote_sections: Vec<String>,
    /// `(branch name, value)` pairs from `branch.<name>.remote`.
    pub(super) branch_remotes: Vec<(String, String)>,
}

pub(super) struct Remote {
    pub(super) name: String,
    pub(super) url: String,
}

struct Section {
    name: String,
    subsection: Option<String>,
}

pub(super) fn parse_config(text: &str) -> Result<ParsedConfig, String> {
    let mut parsed = ParsedConfig::default();
    let mut section = None;
    for physical in physical_lines(text)? {
        let line = strip_comment(physical).trim().to_owned();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            section = Some(start_section(&mut parsed, &line)?);
            continue;
        }
        let Some(section_ref) = section.as_ref() else {
            return Err("invalid Git config line before a section".into());
        };
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("invalid Git config key: {line}"));
        };
        let key = key.trim();
        if key.is_empty() || key.chars().any(char::is_whitespace) {
            return Err(format!("invalid Git config key: {key}"));
        }
        let value = parse_value(value.trim())?;
        accept_key(&mut parsed, section_ref, key, &value)?;
    }
    Ok(parsed)
}

/// Splits the file into physical lines and refuses the three shapes that
/// Git and this parser could read differently.
fn physical_lines(text: &str) -> Result<Vec<&str>, String> {
    if text.contains('\0') {
        return Err(NUL_REFUSAL.into());
    }
    let bytes = text.as_bytes();
    if bytes
        .iter()
        .enumerate()
        .any(|(index, byte)| *byte == b'\r' && bytes.get(index + 1) != Some(&b'\n'))
    {
        return Err(CR_REFUSAL.into());
    }
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim_end().ends_with('\\') {
            return Err(BACKSLASH_REFUSAL.into());
        }
        lines.push(line);
    }
    Ok(lines)
}

/// Reads a section header and records the name of any remote section.
fn start_section(parsed: &mut ParsedConfig, line: &str) -> Result<Section, String> {
    let section = parse_section(line)?;
    if section.name == "remote"
        && let Some(name) = &section.subsection
    {
        parsed.remote_sections.push(name.clone());
    }
    Ok(section)
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' && quoted {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if !quoted && matches!(character, ';' | '#') {
            return &line[..index];
        }
    }
    line
}

/// Reads exactly `[name]` or `[name "subsection"]` and nothing after it.
///
/// Real Git reads whatever follows the closing bracket as a key and value, so a header
/// with trailing text is refused instead of guessed at.
fn parse_section(line: &str) -> Result<Section, String> {
    let invalid = || format!("invalid Git config section: {line}");
    let inner = line.strip_prefix('[').ok_or_else(invalid)?;
    let name_end = inner
        .find(|character: char| character == ']' || character.is_whitespace())
        .ok_or_else(invalid)?;
    let (name, rest) = inner.split_at(name_end);
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return Err(invalid());
    }
    let name = name.to_ascii_lowercase();
    if rest == "]" {
        return Ok(Section {
            name,
            subsection: None,
        });
    }
    let quoted = rest.trim_start().strip_prefix('"').ok_or_else(invalid)?;
    let end = closing_quote(quoted).ok_or_else(invalid)?;
    if &quoted[end + 1..] != "]" {
        return Err(invalid());
    }
    Ok(Section {
        name,
        subsection: Some(unescape_quoted(&quoted[..end])?),
    })
}

/// The index of the first quote that is not escaped by a backslash.
fn closing_quote(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '"' {
            return Some(index);
        }
    }
    None
}

fn parse_value(value: &str) -> Result<String, String> {
    if !value.starts_with('"') {
        return Ok(value.trim().to_owned());
    }
    if !value.ends_with('"') || value.len() < 2 {
        return Err("unterminated quoted Git config value".into());
    }
    unescape_quoted(&value[1..value.len() - 1])
}

fn unescape_quoted(value: &str) -> Result<String, String> {
    let mut output = String::new();
    let mut escaped = false;
    for character in value.chars() {
        if escaped {
            output.push(match character {
                'n' => '\n',
                't' => '\t',
                'b' => '\u{0008}',
                'f' => '\u{000C}',
                other => other,
            });
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else {
            output.push(character);
        }
    }
    if escaped {
        return Err("Git config value ends with an escape".into());
    }
    Ok(output)
}

fn accept_key(
    parsed: &mut ParsedConfig,
    section: &Section,
    original_key: &str,
    value: &str,
) -> Result<(), String> {
    let key = original_key.to_ascii_lowercase();
    match section.name.as_str() {
        "core" if section.subsection.is_none() => accept_core(section, original_key, &key),
        "remote" if has_subsection(section) => {
            accept_remote(parsed, section, original_key, &key, value)
        }
        "branch" if has_subsection(section) => {
            accept_branch(parsed, section, original_key, &key, value)
        }
        "user" | "init" | "pull" | "push" | "fetch"
            if section.subsection.is_none() && allowed_simple_key(section.name.as_str(), &key) =>
        {
            Ok(())
        }
        // Includes and every unlisted key are refused here, so include files never load.
        _ => Err(rejected_key(section, original_key)),
    }
}

fn has_subsection(section: &Section) -> bool {
    section
        .subsection
        .as_deref()
        .is_some_and(|name| !name.is_empty())
}

fn accept_core(section: &Section, original_key: &str, key: &str) -> Result<(), String> {
    if matches!(
        key,
        "repositoryformatversion"
            | "filemode"
            | "bare"
            | "logallrefupdates"
            | "ignorecase"
            | "precomposeunicode"
            | "symlinks"
    ) {
        Ok(())
    } else {
        Err(rejected_key(section, original_key))
    }
}

fn accept_remote(
    parsed: &mut ParsedConfig,
    section: &Section,
    original_key: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    if !matches!(key, "url" | "fetch") {
        return Err(rejected_key(section, original_key));
    }
    if key == "url" {
        parsed.remotes.push(Remote {
            name: section.subsection.clone().unwrap_or_default(),
            url: value.to_owned(),
        });
    }
    Ok(())
}

fn accept_branch(
    parsed: &mut ParsedConfig,
    section: &Section,
    original_key: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    match key {
        "remote" => {
            let branch = section.subsection.clone().unwrap_or_default();
            parsed.branch_remotes.push((branch, value.to_owned()));
            Ok(())
        }
        "merge" | "rebase" => Ok(()),
        _ => Err(rejected_key(section, original_key)),
    }
}

fn allowed_simple_key(section: &str, key: &str) -> bool {
    match section {
        "user" => matches!(key, "name" | "email"),
        "init" => key == "defaultbranch",
        "pull" => key == "rebase",
        "push" => matches!(key, "default" | "autosetupremote"),
        "fetch" => key == "prune",
        _ => false,
    }
}

fn rejected_key(section: &Section, key: &str) -> String {
    super::git_config::rejected(&display_key(section, key))
}

fn display_key(section: &Section, key: &str) -> String {
    section.subsection.as_ref().map_or_else(
        || format!("{}.{}", section.name, key),
        |subsection| format!("{}.{}.{}", section.name, subsection, key),
    )
}
