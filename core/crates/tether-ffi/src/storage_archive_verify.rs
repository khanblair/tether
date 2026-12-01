//! Checks a saved project ZIP against the files in its project folder.

use super::storage::{StorageError, map_io};
use super::storage_archive::{ArchiveVerifyView, NotArchivedView};
use super::storage_views::directory_size;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt::Write;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use tether_workspace::archive::{ArchiveError, CreateOptions, CreateReport, create_zip};
use zip::ZipArchive;

/// Folder under the app files root where the comparison ZIP is written.
const WORK_FOLDER: &str = ".tmp-verify";

static VERIFY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Checks that `zip_path` holds exactly the files a fresh archive of `root` would hold.
///
/// The comparison ZIP is written under `work_root`, and it is removed before this returns,
/// even when verification fails.
///
/// # Errors
/// Returns `ArchiveMismatch` for the first changed or missing file, or a storage error.
pub(crate) fn verify_folder_against_zip(
    root: &Path,
    work_root: &Path,
    zip_path: &Path,
    include_ignored: bool,
) -> Result<ArchiveVerifyView, StorageError> {
    let work = work_root.join(WORK_FOLDER);
    fs::create_dir_all(&work).map_err(map_io)?;
    let sequence = VERIFY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let expected = work.join(format!(
        ".tether-verify-{}-{sequence}.zip",
        std::process::id()
    ));
    let options = CreateOptions {
        include_ignored,
        ..CreateOptions::default()
    };
    let result = create_zip(root, &expected, &options, &|| false)
        .map_err(map_archive_error)
        .and_then(|report| verify_archive(root, zip_path, &expected, report));
    drop(fs::remove_file(expected));
    result
}

/// Maps an archive error to the storage error shown to the user.
pub(crate) fn map_archive_error(error: ArchiveError) -> StorageError {
    match error {
        ArchiveError::Io(error) => map_io(error),
        _ => StorageError::InvalidPath,
    }
}

/// Lowercase SHA-256 of a file, read in one pass.
pub(crate) fn hash_file(path: &Path) -> Result<String, StorageError> {
    let mut file = File::open(path).map_err(map_io)?;
    hash_reader(&mut file).map_err(map_io)
}

fn verify_archive(
    root: &Path,
    archive_path: &Path,
    expected_path: &Path,
    report: CreateReport,
) -> Result<ArchiveVerifyView, StorageError> {
    let mut archive = open_zip(archive_path)?;
    let names = entry_names(&mut archive)?;
    let mut expected = open_zip(expected_path)?;
    for relative in entry_names(&mut expected)? {
        verify_file(root, &mut archive, &names, &relative)?;
    }
    Ok(ArchiveVerifyView {
        files: report.files,
        bytes: report.bytes,
        sha256: hash_file(archive_path)?,
        not_archived: omitted_entries(root, &names)?,
    })
}

fn verify_file(
    root: &Path,
    archive: &mut ZipArchive<File>,
    names: &HashSet<String>,
    relative: &str,
) -> Result<(), StorageError> {
    if !names.contains(relative) {
        return Err(mismatch(relative));
    }
    let source = root.join(relative);
    let metadata = fs::symlink_metadata(&source).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            mismatch(relative)
        } else {
            map_io(error)
        }
    })?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(mismatch(relative));
    }
    let mut entry = archive.by_name(relative).map_err(zip_error)?;
    if entry.size() != metadata.len() {
        return Err(mismatch(relative));
    }
    let archive_hash = hash_reader(&mut entry).map_err(map_io)?;
    if hash_file(&source)? != archive_hash {
        return Err(mismatch(relative));
    }
    Ok(())
}

fn mismatch(relative: &str) -> StorageError {
    StorageError::ArchiveMismatch {
        detail: relative.into(),
    }
}

fn open_zip(path: &Path) -> Result<ZipArchive<File>, StorageError> {
    let file = File::open(path).map_err(map_io)?;
    ZipArchive::new(file).map_err(zip_error)
}

/// Reads every entry name from an open archive, once.
fn entry_names(archive: &mut ZipArchive<File>) -> Result<HashSet<String>, StorageError> {
    let mut names = HashSet::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(zip_error)?;
        names.insert(entry.name().map_err(zip_error)?.into_owned());
    }
    Ok(names)
}

fn omitted_entries(
    root: &Path,
    names: &HashSet<String>,
) -> Result<Vec<NotArchivedView>, StorageError> {
    let top_level: HashSet<&str> = names.iter().map(|name| top_level_part(name)).collect();
    let mut omitted = Vec::new();
    for entry in fs::read_dir(root).map_err(map_io)? {
        let entry = entry.map_err(map_io)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !top_level.contains(name.as_str()) {
            omitted.push(NotArchivedView {
                path: name,
                bytes: directory_size(&entry.path()).map_err(map_io)?,
            });
        }
    }
    omitted.sort_by(|left, right| {
        right
            .bytes
            .cmp(&left.bytes)
            .then_with(|| left.path.cmp(&right.path))
    });
    omitted.truncate(20);
    Ok(omitted)
}

/// The first path part of an archive entry name, such as `src` for `src/main.rs`.
fn top_level_part(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

fn hash_reader(reader: &mut impl Read) -> io::Result<String> {
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(hex(digest.finalize().as_slice()))
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        if write!(output, "{byte:02x}").is_err() {
            break;
        }
    }
    output
}

#[expect(clippy::needless_pass_by_value, reason = "map_err consumes ZipError")]
fn zip_error(error: zip::result::ZipError) -> StorageError {
    StorageError::Io {
        detail: error.to_string(),
    }
}
