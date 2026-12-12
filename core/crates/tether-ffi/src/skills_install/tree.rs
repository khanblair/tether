//! Walks an extracted skill tree: finds the skill folder and reads its files.

use std::fs;
use std::path::{Path, PathBuf};

use crate::skills::SkillsRuntimeError;

/// Finds the single folder that holds a `SKILL.md` file.
pub(super) fn find_skill_dir(root: &Path) -> Result<PathBuf, SkillsRuntimeError> {
    find_skill_dir_from(collect_skill_dirs(root)?)
}

/// Finds one skill folder whose archive path ends with the URL's folder path.
pub(super) fn find_skill_dir_at(root: &Path, folder: &str) -> Result<PathBuf, SkillsRuntimeError> {
    let folder = Path::new(folder);
    let components = folder.components().collect::<Vec<_>>();
    if components.is_empty()
        || components
            .iter()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(SkillsRuntimeError::NotASkill);
    }
    let candidates = collect_skill_dirs(root)?
        .into_iter()
        .filter(|path| {
            path.strip_prefix(root).is_ok_and(|relative| {
                relative
                    .components()
                    .collect::<Vec<_>>()
                    .ends_with(&components)
            })
        })
        .collect::<Vec<_>>();
    if candidates.len() != 1 {
        return find_skill_dir_from(candidates);
    }
    find_skill_dir_from(collect_skill_dirs(&candidates[0])?)
}

fn find_skill_dir_from(mut found: Vec<PathBuf>) -> Result<PathBuf, SkillsRuntimeError> {
    found.sort();
    found.dedup();
    match found.as_slice() {
        [] => Err(SkillsRuntimeError::NotASkill),
        [one] => Ok(one.clone()),
        many => Err(SkillsRuntimeError::SeveralSkills {
            names: many
                .iter()
                .filter_map(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .map(str::to_owned)
                })
                .collect(),
        }),
    }
}

fn collect_skill_dirs(root: &Path) -> Result<Vec<PathBuf>, SkillsRuntimeError> {
    let mut found = Vec::new();
    collect_skill_dirs_into(root, &mut found)?;
    Ok(found)
}

fn collect_skill_dirs_into(
    root: &Path,
    found: &mut Vec<PathBuf>,
) -> Result<(), SkillsRuntimeError> {
    for entry in fs::read_dir(root)
        .map_err(|_| SkillsRuntimeError::NotASkill)?
        .flatten()
    {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|_| SkillsRuntimeError::NotASkill)?;
        if metadata.file_type().is_symlink() {
            return Err(SkillsRuntimeError::NotASkill);
        }
        if metadata.is_dir() {
            collect_skill_dirs_into(&path, found)?;
            continue;
        }
        if path.file_name().and_then(|name| name.to_str()) == Some("SKILL.md") {
            found.extend(path.parent().map(Path::to_path_buf));
        }
    }
    Ok(())
}

/// Reads every file under a skill folder, sorted by relative path.
pub(super) fn read_files(root: &Path) -> Result<Vec<(String, Vec<u8>)>, SkillsRuntimeError> {
    let mut files = Vec::new();
    collect_files(root, root, &mut files)?;
    files.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(files)
}

fn collect_files(
    root: &Path,
    current: &Path,
    files: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), SkillsRuntimeError> {
    for entry in fs::read_dir(current)
        .map_err(|_| SkillsRuntimeError::Unavailable)?
        .flatten()
    {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|_| SkillsRuntimeError::Unavailable)?;
        if metadata.file_type().is_symlink() {
            return Err(SkillsRuntimeError::Blocked);
        }
        if metadata.is_dir() {
            collect_files(root, &path, files)?;
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|_| SkillsRuntimeError::Unavailable)?
            .to_string_lossy()
            .replace('\\', "/");
        files.push((
            relative,
            fs::read(path).map_err(|_| SkillsRuntimeError::Unavailable)?,
        ));
    }
    Ok(())
}
