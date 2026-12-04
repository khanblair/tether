//! Pure planning for prune-only skill upkeep.

use std::fs;
use std::io;
use std::path::Path;

const DAY_MS: i64 = 86_400_000;
const STALE_AFTER_MS: i64 = 14 * DAY_MS;
const ARCHIVE_AFTER_MS: i64 = 30 * DAY_MS;
const ARCHIVE_MARKER: &str = ".tether-archived-at";

/// The location that owns a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillScope {
    /// A private user skill.
    User,
    /// A trusted project skill.
    Project,
    /// A skill shipped with the app.
    Bundled,
}

/// The file-backed upkeep state of a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkillState {
    /// The skill is available.
    Active,
    /// The skill has not been used recently.
    Stale,
    /// The skill is in the archive folder.
    Archived,
}

/// Usage data used to plan one upkeep run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillUsage {
    /// Skill name.
    pub name: String,
    /// Skill location.
    pub scope: SkillScope,
    /// Last use time in Unix milliseconds.
    pub last_used_at: Option<i64>,
    /// Install or creation time in Unix milliseconds.
    pub created_at: i64,
    /// Current file-backed state.
    pub state: SkillState,
}

/// One state change planned by upkeep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpkeepAction {
    /// Skill name.
    pub name: String,
    /// State before the run.
    pub from: SkillState,
    /// State after the run.
    pub to: SkillState,
}

/// Plans stale and archived transitions without deleting any skill.
#[must_use]
pub fn plan_upkeep(skills: &[SkillUsage], now_ms: i64) -> Vec<UpkeepAction> {
    skills
        .iter()
        .filter(|skill| skill.scope != SkillScope::Bundled)
        .filter_map(|skill| action_for(skill, now_ms))
        .collect()
}

/// Removes archived skill folders older than the configured limit.
///
/// The marker written when a skill is archived is authoritative. Older archives without a
/// marker use the folder modified time. A zero limit keeps every archive.
///
/// # Errors
/// Returns an I/O error when the archive cannot be inspected or a folder cannot be removed.
pub fn trim_archive(skills_root: &Path, max_age_days: u32, now_ms: i64) -> io::Result<u64> {
    if max_age_days == 0 {
        return Ok(0);
    }
    let archive = skills_root.join(".archive");
    let entries = match fs::read_dir(&archive) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    let limit = i64::from(max_age_days).saturating_mul(DAY_MS);
    let mut removed = 0;
    for entry in entries {
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        let archived_at = archive_time(&entry.path(), &metadata)?;
        if now_ms.saturating_sub(archived_at) >= limit {
            fs::remove_dir_all(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn archive_time(path: &Path, metadata: &fs::Metadata) -> io::Result<i64> {
    let marker = path.join(ARCHIVE_MARKER);
    match fs::read_to_string(marker) {
        Ok(value) => match value.trim().parse() {
            Ok(timestamp) => Ok(timestamp),
            Err(_) => directory_mtime(metadata),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            metadata.modified().and_then(|_| directory_mtime(metadata))
        }
        Err(error) => Err(error),
    }
}

fn directory_mtime(metadata: &fs::Metadata) -> io::Result<i64> {
    metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "archive time is before epoch"))
        .and_then(|duration| {
            i64::try_from(duration.as_millis()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "archive time is too large")
            })
        })
}

fn action_for(skill: &SkillUsage, now_ms: i64) -> Option<UpkeepAction> {
    let reference = skill.last_used_at.unwrap_or(skill.created_at);
    let unused = now_ms.saturating_sub(reference);
    let to = if skill
        .last_used_at
        .is_some_and(|last| now_ms.saturating_sub(last) < STALE_AFTER_MS)
    {
        SkillState::Active
    } else if unused >= ARCHIVE_AFTER_MS {
        SkillState::Archived
    } else if unused >= STALE_AFTER_MS {
        SkillState::Stale
    } else {
        SkillState::Active
    };
    (to != skill.state).then(|| UpkeepAction {
        name: skill.name.clone(),
        from: skill.state,
        to,
    })
}
