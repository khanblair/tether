use std::fs;
use std::io;
use std::path::Path;

use crate::pack::{PackError, validate_name};

/// The result of removing runtime pack storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveReport {
    /// Bytes in regular files that were removed. Symlinks count as zero bytes.
    pub bytes_freed: u64,
    /// Files, directories, and symlinks that were removed.
    pub paths_removed: u64,
}

/// Disk usage for one installed runtime pack version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackUsage {
    /// Pack identifier.
    pub id: String,
    /// Installed pack version.
    pub version: String,
    /// Bytes in regular files below the version folder.
    pub bytes: u64,
}

/// Removes one runtime pack version or every version for a pack.
///
/// # Errors
/// Returns a path or storage error when a pack name or storage folder is invalid.
pub fn remove_pack(
    packs_root: &Path,
    id: &str,
    version: Option<&str>,
) -> Result<RemoveReport, PackError> {
    validate_pack_name(id)?;
    if let Some(version) = version {
        validate_pack_name(version)?;
    }
    if !ensure_root(packs_root, id)? {
        return Ok(RemoveReport::default());
    }
    let id_root = packs_root.join(id);
    if version.is_none() {
        return remove_pack_entry(&id_root, id);
    }
    if !ensure_real_directory(&id_root, id)? {
        return Ok(RemoveReport::default());
    }
    let version = version.ok_or_else(|| path_error(id))?;
    let version_path = id_root.join(version);
    remove_pack_entry(&version_path, id)
}

/// Keeps the newest semantic version of every runtime pack and removes stale staging folders.
///
/// Version folders that are not semantic versions are left alone. Semantic versions use three
/// numeric components, and comparison is numeric, so `0.10.0` is newer than `0.9.0`.
///
/// # Errors
/// Returns a storage error when the pack root cannot be read or a removal fails.
pub fn prune_old_versions(packs_root: &Path) -> Result<RemoveReport, PackError> {
    if !ensure_root(packs_root, "")? {
        return Ok(RemoveReport::default());
    }
    let ids = directory_entries(packs_root, "")?;
    ids.into_iter()
        .try_fold(RemoveReport::default(), |report, id_entry| {
            prune_pack_versions(packs_root, &id_entry, report)
        })
}

/// Measures installed runtime pack versions without following symlinks.
///
/// The result is sorted by pack identifier and then version. Symlinks are ignored as installed
/// folders and count as zero bytes when they occur below a version folder.
///
/// # Errors
/// Returns a storage error when the pack root cannot be read.
pub fn packs_disk_usage(packs_root: &Path) -> Result<Vec<PackUsage>, PackError> {
    if !ensure_root(packs_root, "")? {
        return Ok(Vec::new());
    }
    let mut usage = Vec::new();
    for id_entry in directory_entries(packs_root, "")? {
        add_pack_usage(&mut usage, packs_root, &id_entry)?;
    }
    usage.sort_by(|left, right| (&left.id, &left.version).cmp(&(&right.id, &right.version)));
    Ok(usage)
}

fn validate_pack_name(name: &str) -> Result<(), PackError> {
    validate_name(name).map_err(|_| PackError::Path {
        id: name.into(),
        path: String::new(),
    })
}

fn ensure_root(path: &Path, id: &str) -> Result<bool, PackError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(path_error(id))
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(io_error(id)),
    }
}

fn ensure_real_directory(path: &Path, id: &str) -> Result<bool, PackError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(path_error(id))
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(io_error(id)),
    }
}

fn remove_pack_entry(path: &Path, id: &str) -> Result<RemoveReport, PackError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(RemoveReport::default());
        }
        Err(_) => return Err(io_error(id)),
    };
    if !metadata.file_type().is_symlink() && !metadata.is_dir() {
        return Err(path_error(id));
    }
    let report = measure_removal(path, id)?;
    remove_path(path, id)?;
    Ok(report)
}

fn directory_entries(path: &Path, id: &str) -> Result<Vec<fs::DirEntry>, PackError> {
    fs::read_dir(path)
        .map_err(|_| io_error(id))?
        .map(|entry| entry.map_err(|_| io_error(id)))
        .collect()
}

fn prune_pack_versions(
    packs_root: &Path,
    id_entry: &fs::DirEntry,
    mut report: RemoveReport,
) -> Result<RemoveReport, PackError> {
    let id = id_entry.file_name().to_string_lossy().into_owned();
    if validate_name(&id).is_err() {
        return Ok(report);
    }
    let id_root = packs_root.join(&id);
    if !is_real_directory(&id_root)? {
        return Ok(report);
    }
    let mut versions = Vec::new();
    for entry in directory_entries(&id_root, &id)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_staging_folder(&name) {
            report = add_removal(&mut report, &entry.path(), &id)?;
            continue;
        }
        let Some(version) = parse_version(&name) else {
            continue;
        };
        if !is_real_directory(&entry.path())? {
            continue;
        }
        versions.push((version, name, entry.path()));
    }
    remove_old_versions(versions, &id, report)
}

fn remove_old_versions(
    versions: Vec<((u64, u64, u64), String, std::path::PathBuf)>,
    id: &str,
    report: RemoveReport,
) -> Result<RemoveReport, PackError> {
    if versions.len() <= 1 {
        return Ok(report);
    }
    let newest = versions
        .iter()
        .max_by(|left, right| left.0.cmp(&right.0))
        .map(|(_, name, _)| name.clone())
        .ok_or_else(|| io_error(id))?;
    versions
        .into_iter()
        .filter(|(_, name, _)| name != &newest)
        .try_fold(report, |mut report, (_, _, path)| {
            report = add_removal(&mut report, &path, id)?;
            Ok(report)
        })
}

fn add_pack_usage(
    usage: &mut Vec<PackUsage>,
    packs_root: &Path,
    id_entry: &fs::DirEntry,
) -> Result<(), PackError> {
    let id = id_entry.file_name().to_string_lossy().into_owned();
    if validate_name(&id).is_err() || !is_real_directory(&packs_root.join(&id))? {
        return Ok(());
    }
    for entry in directory_entries(&packs_root.join(&id), &id)? {
        let version = entry.file_name().to_string_lossy().into_owned();
        if is_staging_folder(&version) || validate_name(&version).is_err() {
            continue;
        }
        if is_real_directory(&entry.path())? {
            usage.push(PackUsage {
                id: id.clone(),
                version,
                bytes: measure_usage(&entry.path(), &id)?,
            });
        }
    }
    Ok(())
}

fn is_real_directory(path: &Path) -> Result<bool, PackError> {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
        .map_err(|_| io_error(""))
}

fn parse_version(value: &str) -> Option<(u64, u64, u64)> {
    let mut components = value.split('.');
    let major = components.next()?.parse().ok()?;
    let minor = components.next()?.parse().ok()?;
    let patch = components.next()?.parse().ok()?;
    components.next().is_none().then_some((major, minor, patch))
}

fn is_staging_folder(name: &str) -> bool {
    name.starts_with('.') && (name.contains(".tmp-") || name.as_bytes().ends_with(b".old"))
}

fn add_removal(
    report: &mut RemoveReport,
    path: &Path,
    id: &str,
) -> Result<RemoveReport, PackError> {
    let item = measure_removal(path, id)?;
    remove_path(path, id)?;
    report.bytes_freed = report.bytes_freed.saturating_add(item.bytes_freed);
    report.paths_removed = report.paths_removed.saturating_add(item.paths_removed);
    Ok(*report)
}

fn measure_removal(path: &Path, id: &str) -> Result<RemoveReport, PackError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| io_error(id))?;
    if metadata.file_type().is_symlink() {
        return Ok(RemoveReport {
            bytes_freed: 0,
            paths_removed: 1,
        });
    }
    if !metadata.is_dir() {
        return Ok(RemoveReport {
            bytes_freed: metadata.len(),
            paths_removed: 1,
        });
    }
    let nested = directory_entries(path, id)?.into_iter().try_fold(
        RemoveReport::default(),
        |report, entry| {
            let child = measure_removal(&entry.path(), id)?;
            Ok::<_, PackError>(RemoveReport {
                bytes_freed: report.bytes_freed.saturating_add(child.bytes_freed),
                paths_removed: report.paths_removed.saturating_add(child.paths_removed),
            })
        },
    )?;
    Ok(RemoveReport {
        bytes_freed: nested.bytes_freed,
        paths_removed: nested.paths_removed.saturating_add(1),
    })
}

fn measure_usage(path: &Path, id: &str) -> Result<u64, PackError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| io_error(id))?;
    if metadata.file_type().is_symlink() {
        return Ok(0);
    }
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    directory_entries(path, id)?
        .into_iter()
        .try_fold(0_u64, |bytes, entry| {
            Ok(bytes.saturating_add(measure_usage(&entry.path(), id)?))
        })
}

fn remove_path(path: &Path, id: &str) -> Result<(), PackError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| io_error(id))?;
    let result = if metadata.is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    result.map_err(|_| io_error(id))
}

fn path_error(id: &str) -> PackError {
    PackError::Path {
        id: id.into(),
        path: String::new(),
    }
}

fn io_error(id: &str) -> PackError {
    PackError::Io {
        id: id.into(),
        path: String::new(),
    }
}
