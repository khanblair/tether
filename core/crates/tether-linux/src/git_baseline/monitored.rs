//! Monitored folders and files outside the fixed lists of the Git baseline.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{BaselineEntry, BaselineError, MUSL_PATH_PREFIX, MUSL_PATH_SUFFIX, add_file, changed};

pub(super) fn add_all_directory(
    rootfs: &Path,
    relative_directory: &str,
    files: &mut BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    let directory = rootfs.join(relative_directory);
    let metadata = fs::symlink_metadata(&directory).map_err(|_| changed(relative_directory))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(changed(relative_directory));
    }
    for entry in fs::read_dir(&directory)
        .map_err(|_| BaselineError::Io("read monitored directory".into()))?
    {
        let entry = entry.map_err(|_| BaselineError::Io("read monitored entry".into()))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let relative = format!("{relative_directory}/{name}");
        let metadata = fs::symlink_metadata(entry.path())
            .map_err(|_| BaselineError::Io("inspect monitored entry".into()))?;
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            add_all_directory(rootfs, &relative, files)?;
        } else {
            add_file(rootfs, &relative, true, files)?;
        }
    }
    Ok(())
}

pub(super) fn add_matching_files(
    rootfs: &Path,
    relative_directory: &str,
    files: &mut BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    let directory = rootfs.join(relative_directory);
    let entries = fs::read_dir(&directory)
        .map_err(|_| BaselineError::Io("read monitored directory".into()))?;
    for entry in entries {
        let entry = entry.map_err(|_| BaselineError::Io("read monitored entry".into()))?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with(MUSL_PATH_PREFIX) && name.ends_with(MUSL_PATH_SUFFIX) {
            add_file(rootfs, &format!("{relative_directory}/{name}"), true, files)?;
        }
    }
    Ok(())
}
