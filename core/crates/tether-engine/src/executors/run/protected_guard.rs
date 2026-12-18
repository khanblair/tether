use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use super::RunReport;

const PROTECTED_NOTICE: &str =
    "Protected files change only through the edit tools, which ask first.";

pub(super) struct Snapshot {
    workspace: PathBuf,
    entries: BTreeMap<PathBuf, Entry>,
}

struct Entry {
    hash: [u8; 32],
    content: Content,
}

enum Content {
    File(Vec<u8>),
    Symlink(PathBuf),
}

pub(super) fn capture(workspace: &Path) -> Result<Snapshot, String> {
    Ok(Snapshot {
        workspace: workspace.to_owned(),
        entries: capture_entries(workspace)?,
    })
}

pub(super) fn finish(
    result: Result<RunReport, String>,
    snapshot: Option<Snapshot>,
) -> Result<RunReport, String> {
    let Some(snapshot) = snapshot else {
        return result;
    };
    let changed = changed_entries(&snapshot)?;
    if changed.is_empty() {
        return result;
    }
    let notice = notice(&changed);
    match result {
        Ok(mut report) => {
            report.output.push('\n');
            report.output.push_str(&notice);
            Ok(report)
        }
        Err(error) => Err(format!("{error}\n{notice}")),
    }
}

fn capture_entries(workspace: &Path) -> Result<BTreeMap<PathBuf, Entry>, String> {
    let mut entries = BTreeMap::new();
    for item in
        fs::read_dir(workspace).map_err(|error| format!("protected file scan failed: {error}"))?
    {
        let item = item.map_err(|error| format!("protected file scan failed: {error}"))?;
        let path = item.path();
        let name = item.file_name().to_string_lossy().to_ascii_lowercase();
        if is_root_file(&name) {
            add_entry(workspace, &path, &mut entries)?;
        }
        if matches!(name.as_str(), ".tether" | ".agents") {
            add_skills_directory(workspace, &path, &mut entries)?;
        }
    }
    Ok(entries)
}

fn is_root_file(name: &str) -> bool {
    matches!(name, "tether.md" | "agents.md" | "claude.md")
}

fn add_skills_directory(
    workspace: &Path,
    parent: &Path,
    entries: &mut BTreeMap<PathBuf, Entry>,
) -> Result<(), String> {
    let metadata = fs::symlink_metadata(parent)
        .map_err(|error| format!("protected file scan failed: {error}"))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Ok(());
    }
    for item in
        fs::read_dir(parent).map_err(|error| format!("protected file scan failed: {error}"))?
    {
        let item = item.map_err(|error| format!("protected file scan failed: {error}"))?;
        let name = item.file_name();
        if name.to_string_lossy().eq_ignore_ascii_case("config.toml")
            && parent
                .file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(".tether"))
        {
            add_entry(workspace, &item.path(), entries)?;
        } else if name.to_string_lossy().eq_ignore_ascii_case("skills") {
            collect_tree(workspace, &item.path(), entries)?;
        }
    }
    Ok(())
}

fn collect_tree(
    workspace: &Path,
    directory: &Path,
    entries: &mut BTreeMap<PathBuf, Entry>,
) -> Result<(), String> {
    let metadata = fs::symlink_metadata(directory)
        .map_err(|error| format!("protected file scan failed: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return add_entry(workspace, directory, entries);
    }
    for item in
        fs::read_dir(directory).map_err(|error| format!("protected file scan failed: {error}"))?
    {
        let item = item.map_err(|error| format!("protected file scan failed: {error}"))?;
        let path = item.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("protected file scan failed: {error}"))?;
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            collect_tree(workspace, &path, entries)?;
        } else {
            add_entry(workspace, &path, entries)?;
        }
    }
    Ok(())
}

fn add_entry(
    workspace: &Path,
    path: &Path,
    entries: &mut BTreeMap<PathBuf, Entry>,
) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("protected file scan failed: {error}"))?;
    let content = if metadata.file_type().is_symlink() {
        Content::Symlink(
            fs::read_link(path).map_err(|error| format!("protected file scan failed: {error}"))?,
        )
    } else if metadata.is_file() {
        Content::File(
            fs::read(path).map_err(|error| format!("protected file scan failed: {error}"))?,
        )
    } else {
        return Ok(());
    };
    let hash = hash_content(&content);
    let relative = path
        .strip_prefix(workspace)
        .map_err(|_| "protected file scan escaped the workspace".to_owned())?
        .to_owned();
    entries.insert(relative, Entry { hash, content });
    Ok(())
}

fn hash_content(content: &Content) -> [u8; 32] {
    let bytes = match content {
        Content::File(bytes) => bytes.clone(),
        Content::Symlink(path) => path.to_string_lossy().as_bytes().to_vec(),
    };
    let digest = Sha256::digest(&bytes);
    let mut hash = [0; 32];
    hash.copy_from_slice(&digest);
    hash
}

fn changed_entries(snapshot: &Snapshot) -> Result<Vec<PathBuf>, String> {
    let current = capture_entries(&snapshot.workspace)?;
    let changed: BTreeSet<&PathBuf> = snapshot
        .entries
        .keys()
        .chain(current.keys())
        .filter(|path| {
            snapshot.entries.get(*path).map(|entry| entry.hash)
                != current.get(*path).map(|entry| entry.hash)
        })
        .collect();
    // Remove what a command added or changed first. A restore may replace a swapped parent (a
    // symlink in place of a folder), and a stale entry must not remove the restored folder after.
    for path in &changed {
        if current.contains_key(*path) {
            remove_path(&snapshot.workspace.join(path))?;
        }
    }
    for path in &changed {
        if let Some(previous) = snapshot.entries.get(*path) {
            restore_path(&snapshot.workspace, path, previous)?;
        }
    }
    Ok(changed.into_iter().cloned().collect())
}

fn restore_path(workspace: &Path, relative: &Path, previous: &Entry) -> Result<(), String> {
    let path = workspace.join(relative);
    if let Some(parent) = path.parent() {
        ensure_real_directories(workspace, parent)?;
    }
    match &previous.content {
        Content::File(bytes) => fs::write(&path, bytes),
        Content::Symlink(target) => create_symlink(target, &path),
    }
    .map_err(|error| format!("protected file restore failed: {error}"))
}

/// Makes each directory from the workspace down to `parent` a real directory. A command may have
/// swapped one for a symlink or a file, and writing through a symlink would leave the workspace.
/// The swapped entry is removed (a symlink is unlinked, never followed) and a directory takes its
/// place.
fn ensure_real_directories(workspace: &Path, parent: &Path) -> Result<(), String> {
    let relative = parent
        .strip_prefix(workspace)
        .map_err(|_| "protected file restore escaped the workspace".to_owned())?;
    let mut path = workspace.to_owned();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err("protected file restore escaped the workspace".to_owned());
        };
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => continue,
            Ok(_) => remove_path(&path)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("protected file restore failed: {error}")),
        }
        fs::create_dir(&path).map_err(|error| format!("protected file restore failed: {error}"))?;
    }
    Ok(())
}

fn remove_path(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("protected file restore failed: {error}"))?;
    if metadata.is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .map_err(|error| format!("protected file restore failed: {error}"))
}

#[cfg(unix)]
fn create_symlink(target: &Path, path: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, path)
}

#[cfg(not(unix))]
fn create_symlink(_target: &Path, _path: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("symlinks are unavailable"))
}

fn notice(paths: &[PathBuf]) -> String {
    let names = paths
        .iter()
        .map(|path| path.to_string_lossy())
        .collect::<Vec<_>>()
        .join(", ");
    format!("Protected files changed: {names}. {PROTECTED_NOTICE}")
}

#[cfg(test)]
mod tests {
    use super::{capture, finish};
    use crate::executors::{RunReport, RunStatus};
    use std::fs;
    use std::time::Duration;

    fn report() -> RunReport {
        RunReport {
            status: RunStatus::Exited(0),
            output: "done".into(),
            duration: Duration::ZERO,
            output_truncated: false,
        }
    }

    #[test]
    fn auto_guard_reverts_root_and_skill_changes() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("AGENTS.md"), "old").unwrap();
        let snapshot = capture(root.path()).unwrap();
        fs::write(root.path().join("AGENTS.md"), "new").unwrap();
        fs::create_dir_all(root.path().join(".agents/skills/x")).unwrap();
        fs::write(root.path().join(".agents/skills/x/SKILL.md"), "new").unwrap();

        let result = finish(Ok(report()), Some(snapshot)).unwrap();

        assert_eq!(
            fs::read_to_string(root.path().join("AGENTS.md")).unwrap(),
            "old"
        );
        assert!(!root.path().join(".agents/skills/x/SKILL.md").exists());
        assert!(result.output.contains("AGENTS.md"));
        assert!(result.output.contains(".agents/skills/x/SKILL.md"));
    }

    #[test]
    fn unprotected_changes_are_kept_and_clean_runs_are_silent() {
        let root = tempfile::tempdir().unwrap();
        let snapshot = capture(root.path()).unwrap();
        fs::write(root.path().join("notes.txt"), "new").unwrap();

        let result = finish(Ok(report()), Some(snapshot)).unwrap();

        assert_eq!(
            fs::read_to_string(root.path().join("notes.txt")).unwrap(),
            "new"
        );
        assert_eq!(result.output, "done");
    }

    #[test]
    fn bypass_has_no_snapshot_guard() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("AGENTS.md"), "old").unwrap();

        let result = finish(Ok(report()), None).unwrap();

        fs::write(root.path().join("AGENTS.md"), "new").unwrap();
        assert_eq!(result.output, "done");
        assert_eq!(
            fs::read_to_string(root.path().join("AGENTS.md")).unwrap(),
            "new"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_parent_never_lets_a_restore_write_outside_the_workspace() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join(".agents/skills/x")).unwrap();
        fs::write(root.path().join(".agents/skills/x/SKILL.md"), "old").unwrap();
        let snapshot = capture(root.path()).unwrap();
        fs::remove_dir_all(root.path().join(".agents")).unwrap();
        symlink(outside.path(), root.path().join(".agents")).unwrap();

        let result = finish(Ok(report()), Some(snapshot)).unwrap();

        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        let restored = root.path().join(".agents");
        assert!(
            !fs::symlink_metadata(&restored)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(restored.join("skills/x/SKILL.md")).unwrap(),
            "old"
        );
        assert!(result.output.contains(".agents/skills/x/SKILL.md"));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_skills_folder_is_replaced_by_the_saved_folder() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join(".tether/skills/y")).unwrap();
        fs::write(root.path().join(".tether/skills/y/SKILL.md"), "old").unwrap();
        let snapshot = capture(root.path()).unwrap();
        fs::remove_dir_all(root.path().join(".tether/skills")).unwrap();
        symlink(outside.path(), root.path().join(".tether/skills")).unwrap();

        finish(Ok(report()), Some(snapshot)).unwrap();

        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        assert_eq!(
            fs::read_to_string(root.path().join(".tether/skills/y/SKILL.md")).unwrap(),
            "old"
        );
    }
}
