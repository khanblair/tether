//! Guarded, atomic edits to one workspace file.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::PathGuard;

/// One line in a unified-diff hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HunkLine {
    /// A line shared by the old and new file.
    Context(String),
    /// A line present only in the new file.
    Added(String),
    /// A line present only in the old file.
    Removed(String),
}

/// The header and lines of one unified-diff hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// One-based old-file start line.
    pub old_start: u32,
    /// Number of old-file lines represented by the hunk.
    pub old_len: u32,
    /// One-based new-file start line.
    pub new_start: u32,
    /// Number of new-file lines represented by the hunk.
    pub new_len: u32,
    /// Hunk lines without their diff prefixes or line endings.
    pub lines: Vec<HunkLine>,
}

/// The file range changed by a successful hunk revert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevertOutcome {
    /// One-based first line of the resulting range.
    pub start_line: u32,
    /// One-based last line of the resulting range.
    pub end_line: u32,
    /// Whether the file was removed because the hunk created it.
    pub deleted: bool,
}

/// Failure while matching or applying a hunk.
#[derive(Debug, thiserror::Error)]
pub enum RevertError {
    /// The path is outside the guarded workspace.
    #[error("invalid workspace path")]
    InvalidPath,
    /// The hunk header and line list disagree.
    #[error("invalid hunk")]
    InvalidHunk,
    /// The current file no longer contains the hunk's new text.
    #[error("hunk does not match current file")]
    HunkDoesNotMatch,
    /// The file is not UTF-8 text.
    #[error("file is binary")]
    Binary,
    /// The filesystem rejected the operation.
    #[error("workspace edit failed: {0}")]
    Io(#[from] io::Error),
}

/// Reverts one hunk after checking that its new lines still match the file.
///
/// The write is atomic and retains the original file mode and CRLF/LF convention.
///
/// # Errors
/// Returns [`RevertError::HunkDoesNotMatch`] when the file changed since the hunk was read.
pub fn revert_hunk(
    root: impl AsRef<Path>,
    path: impl AsRef<Path>,
    hunk: &Hunk,
) -> Result<RevertOutcome, RevertError> {
    let guard = PathGuard::new(root).map_err(|_| RevertError::InvalidPath)?;
    let target = guard.resolve(path).map_err(|_| RevertError::InvalidPath)?;
    let (before, after) = hunk_lines(hunk)?;
    let bytes = fs::read(&target)?;
    let text = String::from_utf8(bytes.clone()).map_err(|_| RevertError::Binary)?;
    let crlf = text.contains("\r\n");
    let trailing_newline = text.ends_with('\n');
    let current = split_lines(&text, trailing_newline);

    if hunk.old_len == 0 && is_new_file_hunk(hunk, &before, &after) {
        if current != after {
            return Err(RevertError::HunkDoesNotMatch);
        }
        fs::remove_file(&target)?;
        return Ok(RevertOutcome {
            start_line: 1,
            end_line: 1,
            deleted: true,
        });
    }

    let index = find_hunk(&current, &after, hunk.new_start).ok_or(RevertError::HunkDoesNotMatch)?;
    let mut updated = current;
    updated.splice(index..index + after.len(), before.iter().cloned());
    atomic_write(&target, &encode_lines(&updated, crlf, trailing_newline))?;
    let start_line = u32::try_from(index + 1).unwrap_or(u32::MAX);
    let end_line = start_line.saturating_add(u32::try_from(before.len()).unwrap_or(u32::MAX));
    Ok(RevertOutcome {
        start_line,
        end_line,
        deleted: false,
    })
}

fn hunk_lines(hunk: &Hunk) -> Result<(Vec<String>, Vec<String>), RevertError> {
    let mut before = Vec::new();
    let mut after = Vec::new();
    for line in &hunk.lines {
        match line {
            HunkLine::Context(text) => {
                before.push(text.clone());
                after.push(text.clone());
            }
            HunkLine::Added(text) => after.push(text.clone()),
            HunkLine::Removed(text) => before.push(text.clone()),
        }
    }
    if before.len() != usize::try_from(hunk.old_len).unwrap_or(usize::MAX)
        || after.len() != usize::try_from(hunk.new_len).unwrap_or(usize::MAX)
    {
        return Err(RevertError::InvalidHunk);
    }
    Ok((before, after))
}

fn is_new_file_hunk(hunk: &Hunk, before: &[String], after: &[String]) -> bool {
    hunk.new_start <= 1
        && before.is_empty()
        && after.len() == usize::try_from(hunk.new_len).unwrap_or(usize::MAX)
        && hunk
            .lines
            .iter()
            .all(|line| matches!(line, HunkLine::Added(_)))
}

fn split_lines(text: &str, trailing_newline: bool) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect::<Vec<_>>();
    if trailing_newline {
        lines.pop();
    }
    lines
}

fn encode_lines(lines: &[String], crlf: bool, trailing_newline: bool) -> Vec<u8> {
    let separator = if crlf { "\r\n" } else { "\n" };
    let mut text = lines.join(separator);
    if trailing_newline {
        text.push_str(separator);
    }
    text.into_bytes()
}

fn find_hunk(current: &[String], expected: &[String], new_start: u32) -> Option<usize> {
    let target = usize::try_from(new_start.saturating_sub(1)).unwrap_or(usize::MAX);
    let low = target.saturating_sub(200);
    let high = target.saturating_add(200).min(current.len());
    let mut candidates = (low..=high).collect::<Vec<_>>();
    candidates.sort_by_key(|index| index.abs_diff(target));
    candidates
        .into_iter()
        .find(|index| current.get(*index..index.saturating_add(expected.len())) == Some(expected))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file has no parent"))?;
    let mode = fs::metadata(path)?.permissions();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |value| value.as_nanos());
    let temp = parent.join(format!(".tether-undo-{}-{stamp}", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::set_permissions(&temp, mode)?;
        fs::rename(&temp, path)?;
        if let Ok(directory) = fs::File::open(parent) {
            drop(directory.sync_all());
        }
        Ok(())
    })();
    if result.is_err() {
        drop(fs::remove_file(&temp));
    }
    result
}
