//! Helpers for rebuilding the vault index.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use super::{InvalidNote, VaultNote, parse_fields, parse_note};

pub(super) fn add_note(
    notes: &mut BTreeMap<String, VaultNote>,
    invalid: &mut Vec<InvalidNote>,
    relative: String,
    absolute: &Path,
) -> io::Result<()> {
    match read_note(&relative, absolute)? {
        Ok(note) => {
            notes.insert(relative, note);
        }
        Err(note) => invalid.push(note),
    }
    Ok(())
}

fn read_note(path: &str, absolute: &Path) -> io::Result<Result<VaultNote, InvalidNote>> {
    let bytes = fs::read(absolute)?;
    let Ok(source) = String::from_utf8(bytes) else {
        return Ok(Err(InvalidNote {
            path: path.to_owned(),
            reason: "not UTF-8".to_owned(),
        }));
    };
    let reason = invalid_note_reason(&source).to_owned();
    Ok(parse_note(path, source.clone()).map_or_else(
        || {
            Err(InvalidNote {
                path: path.to_owned(),
                reason,
            })
        },
        Ok,
    ))
}

fn invalid_note_reason(source: &str) -> &'static str {
    let mut lines = source.lines();
    if lines.next().map(str::trim) != Some("---") {
        return "missing frontmatter";
    }
    let Some(fields) = parse_fields(&mut lines) else {
        return "missing frontmatter";
    };
    if fields
        .get("description")
        .is_none_or(|description| description.trim().is_empty())
    {
        "missing description"
    } else {
        "missing frontmatter"
    }
}
