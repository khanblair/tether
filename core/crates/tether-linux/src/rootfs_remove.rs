use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::LinuxError;
use crate::error::io_error;
use crate::rootfs::RootfsManager;
use crate::rootfs_io::remove_path;

/// The result of removing Linux mode storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveReport {
    /// Bytes in regular files that were removed. Symlinks count as zero bytes.
    pub bytes_freed: u64,
    /// Files, directories, and symlinks that were removed.
    pub paths_removed: u64,
}

/// Disk usage for Linux mode storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinuxUsage {
    /// Bytes below `rootfs/alpine`.
    pub root_bytes: u64,
    /// Bytes below `cache`.
    pub cache_bytes: u64,
    /// Bytes below `rootfs/alpine.previous` and `rootfs/alpine.partial`.
    pub previous_bytes: u64,
    /// Bytes in all other Linux mode files.
    pub other_bytes: u64,
}

#[derive(Clone, Copy)]
enum UsageCategory {
    Root,
    Cache,
    Previous,
    Other,
}

impl RootfsManager {
    /// Removes downloaded root filesystem archives while keeping `cache`.
    ///
    /// # Errors
    /// Returns a path or storage error when the Linux storage root is invalid.
    pub fn remove_download_cache(&self) -> Result<RemoveReport, LinuxError> {
        let exists = self.ensure_storage_root()?;
        if !exists {
            return Ok(RemoveReport::default());
        }
        remove_children(&self.storage_root().join("cache"))
    }

    /// Removes the previous and partial Alpine root filesystems.
    ///
    /// # Errors
    /// Returns a path or storage error when the Linux storage root is invalid.
    pub fn remove_previous_root(&self) -> Result<RemoveReport, LinuxError> {
        let exists = self.ensure_storage_root()?;
        if !exists {
            return Ok(RemoveReport::default());
        }
        let rootfs = self.storage_root().join("rootfs");
        ensure_directory(&rootfs)?;
        remove_entries([
            rootfs.join("alpine.previous"),
            rootfs.join("alpine.partial"),
        ])
    }

    /// Removes all Linux mode storage while keeping `linux_root`.
    ///
    /// # Errors
    /// Returns a path or storage error when the Linux storage root is invalid.
    pub fn remove_all(&self) -> Result<RemoveReport, LinuxError> {
        let exists = self.ensure_storage_root()?;
        if !exists {
            return Ok(RemoveReport::default());
        }
        remove_children(self.storage_root())
    }

    /// Measures Linux mode storage without following symlinks.
    ///
    /// Symlinks count as zero bytes. The four categories count regular files below
    /// the corresponding folders; files in all other locations count as `other`.
    ///
    /// # Errors
    /// Returns a path or storage error when the Linux storage root is invalid.
    pub fn disk_usage(&self) -> Result<LinuxUsage, LinuxError> {
        let exists = self.ensure_storage_root()?;
        if !exists {
            return Ok(LinuxUsage::default());
        }
        usage_for_root(self.storage_root())
    }

    fn ensure_storage_root(&self) -> Result<bool, LinuxError> {
        validate_storage_root(self.storage_root())?;
        match fs::symlink_metadata(self.storage_root()) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => Err(
                LinuxError::Path("Linux storage root is not a directory".into()),
            ),
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err(io_error("inspect Linux storage root")),
        }
    }
}

fn validate_storage_root(path: &Path) -> Result<(), LinuxError> {
    let is_root = path
        .components()
        .next()
        .is_some_and(|component| component == std::path::Component::RootDir)
        && path.components().count() == 1;
    if path.as_os_str().is_empty() || !path.is_absolute() || is_root {
        return Err(LinuxError::Path("Linux storage root path rejected".into()));
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> Result<(), LinuxError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => Err(
            LinuxError::Path("Linux storage folder is not a directory".into()),
        ),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(io_error("inspect Linux storage folder")),
    }
}

fn remove_children(path: &Path) -> Result<RemoveReport, LinuxError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(RemoveReport::default());
        }
        Err(_) => return Err(io_error("inspect Linux storage folder")),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(LinuxError::Path(
            "Linux storage folder is not a directory".into(),
        ));
    }
    let entries = fs::read_dir(path).map_err(|_| io_error("read Linux storage folder"))?;
    let paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| io_error("read Linux storage folder"))?;
    remove_entries(paths)
}

fn remove_entries(paths: impl IntoIterator<Item = PathBuf>) -> Result<RemoveReport, LinuxError> {
    paths.into_iter().try_fold(
        RemoveReport::default(),
        |report, path| -> Result<RemoveReport, LinuxError> {
            let item = measure_removal(&path)?;
            remove_path(&path)?;
            Ok(RemoveReport {
                bytes_freed: report.bytes_freed.saturating_add(item.bytes_freed),
                paths_removed: report.paths_removed.saturating_add(item.paths_removed),
            })
        },
    )
}

fn measure_removal(path: &Path) -> Result<RemoveReport, LinuxError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(RemoveReport::default());
        }
        Err(_) => return Err(io_error("inspect Linux storage path")),
    };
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
    let entries = fs::read_dir(path).map_err(|_| io_error("read Linux storage path"))?;
    let children = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| io_error("read Linux storage path"))?;
    let nested = remove_measurements(children)?;
    Ok(RemoveReport {
        bytes_freed: nested.bytes_freed,
        paths_removed: nested.paths_removed.saturating_add(1),
    })
}

fn remove_measurements(paths: Vec<PathBuf>) -> Result<RemoveReport, LinuxError> {
    paths.into_iter().try_fold(
        RemoveReport::default(),
        |report, path| -> Result<RemoveReport, LinuxError> {
            let item = measure_removal(&path)?;
            Ok(RemoveReport {
                bytes_freed: report.bytes_freed.saturating_add(item.bytes_freed),
                paths_removed: report.paths_removed.saturating_add(item.paths_removed),
            })
        },
    )
}

fn usage_for_root(path: &Path) -> Result<LinuxUsage, LinuxError> {
    let entries = fs::read_dir(path).map_err(|_| io_error("read Linux storage root"))?;
    let mut usage = LinuxUsage::default();
    for entry in entries {
        let entry = entry.map_err(|_| io_error("read Linux storage root"))?;
        let name = entry.file_name();
        if name == "rootfs" {
            add_rootfs_usage(&entry.path(), &mut usage)?;
        } else {
            add_usage(
                &mut usage,
                root_entry_category(&name),
                measure_usage(&entry.path())?,
            );
        }
    }
    Ok(usage)
}

fn root_entry_category(name: &std::ffi::OsStr) -> UsageCategory {
    if name == "cache" {
        UsageCategory::Cache
    } else {
        UsageCategory::Other
    }
}

fn add_rootfs_usage(path: &Path, usage: &mut LinuxUsage) -> Result<(), LinuxError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| io_error("inspect Linux rootfs"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(path).map_err(|_| io_error("read Linux rootfs"))?;
    for entry in entries {
        let entry = entry.map_err(|_| io_error("read Linux rootfs"))?;
        let category = match entry.file_name().to_str() {
            Some("alpine") => UsageCategory::Root,
            Some("alpine.previous" | "alpine.partial") => UsageCategory::Previous,
            _ => UsageCategory::Other,
        };
        add_usage(usage, category, measure_usage(&entry.path())?);
    }
    Ok(())
}

fn add_usage(usage: &mut LinuxUsage, category: UsageCategory, bytes: u64) {
    match category {
        UsageCategory::Root => usage.root_bytes = usage.root_bytes.saturating_add(bytes),
        UsageCategory::Cache => usage.cache_bytes = usage.cache_bytes.saturating_add(bytes),
        UsageCategory::Previous => {
            usage.previous_bytes = usage.previous_bytes.saturating_add(bytes);
        }
        UsageCategory::Other => usage.other_bytes = usage.other_bytes.saturating_add(bytes),
    }
}

fn measure_usage(path: &Path) -> Result<u64, LinuxError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| io_error("inspect Linux storage path"))?;
    if metadata.file_type().is_symlink() {
        return Ok(0);
    }
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let mut entries = fs::read_dir(path).map_err(|_| io_error("read Linux storage path"))?;
    entries.try_fold(0_u64, |bytes, entry| {
        let entry = entry.map_err(|_| io_error("read Linux storage path"))?;
        Ok(bytes.saturating_add(measure_usage(&entry.path())?))
    })
}
