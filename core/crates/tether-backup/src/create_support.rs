//! Input validation and source collection for backup creation.

use std::fmt::Write as FmtWrite;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zip::CompressionMethod;

use crate::BackupError;
use crate::create::{BackupInput, FolderInput};

const MAX_WORK_ATTEMPTS: u32 = 100;

pub(crate) struct SourceFile {
    pub(crate) source: PathBuf,
    pub(crate) archive_path: String,
    pub(crate) method: CompressionMethod,
    pub(crate) project: Option<(String, String)>,
}

pub(crate) struct PreparedInput {
    pub(crate) sources: Vec<SourceFile>,
    pub(crate) total_bytes: u64,
    pub(crate) skipped_links: u64,
}

pub(crate) fn validate_inputs(
    input: &BackupInput,
    dest: &Path,
) -> Result<PreparedInput, BackupError> {
    refuse_existing_destination(dest)?;
    let mut prepared = PreparedInput {
        sources: Vec::new(),
        total_bytes: 0,
        skipped_links: 0,
    };
    add_regular_source(
        &mut prepared,
        &input.database_snapshot,
        "db/tether.db",
        None,
    )?;
    for folder in &input.folders {
        validate_folder_prefix(&folder.zip_prefix)?;
        refuse_destination_in_folder(dest, &folder.path)?;
        collect_folder(folder, &mut prepared)?;
    }
    for project in &input.projects {
        validate_project_id(&project.id)?;
        add_regular_source(
            &mut prepared,
            &project.zip,
            &format!("projects/{}.zip", project.id),
            Some((project.id.clone(), project.name.clone())),
        )?;
    }
    for blob in &input.blobs {
        validate_blob_hash(&blob.hash)?;
        let archive_path = format!("blobs/{}/{}", &blob.hash[..2], blob.hash);
        add_regular_source(&mut prepared, &blob.path, &archive_path, None)?;
    }
    Ok(prepared)
}

fn add_regular_source(
    prepared: &mut PreparedInput,
    source: &Path,
    archive_path: &str,
    project: Option<(String, String)>,
) -> Result<(), BackupError> {
    let metadata = fs::metadata(source).map_err(io_error)?;
    if !metadata.is_file() {
        return Err(io_detail("backup input is not a regular file"));
    }
    prepared.total_bytes = prepared.total_bytes.saturating_add(metadata.len());
    prepared.sources.push(SourceFile {
        source: source.to_path_buf(),
        archive_path: archive_path.to_owned(),
        method: if project.is_some() {
            CompressionMethod::Stored
        } else {
            CompressionMethod::Deflated
        },
        project,
    });
    Ok(())
}

fn collect_folder(folder: &FolderInput, prepared: &mut PreparedInput) -> Result<(), BackupError> {
    let metadata = fs::symlink_metadata(&folder.path).map_err(io_error)?;
    if metadata.file_type().is_symlink() {
        prepared.skipped_links += 1;
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(io_detail("backup folder input is not a directory"));
    }
    walk_folder(folder, &folder.path, prepared)
}

fn walk_folder(
    folder: &FolderInput,
    current: &Path,
    prepared: &mut PreparedInput,
) -> Result<(), BackupError> {
    let mut entries = fs::read_dir(current)
        .map_err(io_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error)?;
    // Visit in name order: read_dir order differs by platform, and the manifest must not.
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in &entries {
        visit_folder_entry(folder, entry, prepared)?;
    }
    Ok(())
}

fn visit_folder_entry(
    folder: &FolderInput,
    entry: &fs::DirEntry,
    prepared: &mut PreparedInput,
) -> Result<(), BackupError> {
    let path = entry.path();
    let relative = path
        .strip_prefix(&folder.path)
        .map_err(|_| io_detail("folder entry is outside its root"))?;
    if is_top_level_skipped(relative, &folder.skip_top_level) {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(&path).map_err(io_error)?;
    if metadata.file_type().is_symlink() {
        prepared.skipped_links += 1;
        return Ok(());
    }
    if metadata.is_dir() {
        return walk_folder(folder, &path, prepared);
    }
    if metadata.is_file() {
        let relative_name = path_to_zip(relative)?;
        prepared.total_bytes = prepared.total_bytes.saturating_add(metadata.len());
        prepared.sources.push(SourceFile {
            source: path,
            archive_path: format!("{}/{}", folder.zip_prefix, relative_name),
            method: CompressionMethod::Deflated,
            project: None,
        });
    }
    Ok(())
}

fn is_top_level_skipped(relative: &Path, skipped: &[String]) -> bool {
    let Some(first) = relative.components().next() else {
        return false;
    };
    let Component::Normal(name) = first else {
        return false;
    };
    skipped.iter().any(|item| name == item.as_str())
}

fn path_to_zip(path: &Path) -> Result<String, BackupError> {
    path.components()
        .map(|component| {
            component
                .as_os_str()
                .to_str()
                .ok_or_else(|| io_detail("backup path is not valid UTF-8"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join("/"))
}

pub(crate) fn make_work_file(work_dir: &Path) -> Result<PathBuf, BackupError> {
    fs::create_dir_all(work_dir).map_err(io_error)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| io_detail("system clock is before the Unix epoch"))?
        .as_nanos();
    for attempt in 0..MAX_WORK_ATTEMPTS {
        let path = work_dir.join(format!(".tether-backup-{stamp}-{attempt}.zip"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    Err(io_detail("could not create a unique backup work file"))
}

pub(crate) fn make_read_work_path(work_dir: &Path) -> Result<PathBuf, BackupError> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| io_detail("system clock is before the Unix epoch"))?
        .as_nanos();
    for attempt in 0..MAX_WORK_ATTEMPTS {
        let path = work_dir.join(format!(".tether-backup-read-{stamp}-{attempt}.zip"));
        if !path.exists() {
            return Ok(path);
        }
    }
    Err(io_detail("could not create a unique backup work file"))
}

fn refuse_existing_destination(dest: &Path) -> Result<(), BackupError> {
    if dest.exists() {
        Err(io_detail("backup destination already exists"))
    } else {
        Ok(())
    }
}

fn refuse_destination_in_folder(dest: &Path, folder: &Path) -> Result<(), BackupError> {
    let folder = fs::canonicalize(folder).map_err(io_error)?;
    let destination = canonical_destination(dest)?;
    if destination.starts_with(folder) {
        return Err(io_detail("backup destination is inside an input folder"));
    }
    Ok(())
}

fn canonical_destination(path: &Path) -> Result<PathBuf, BackupError> {
    let absolute = lexical_absolute(path)?;
    let mut existing = absolute.clone();
    let mut missing = Vec::new();
    while !existing.exists() {
        let name = existing
            .file_name()
            .ok_or_else(|| io_detail("backup destination has no parent"))?;
        missing.push(name.to_owned());
        if !existing.pop() {
            return Err(io_detail("backup destination has no existing ancestor"));
        }
    }
    let mut canonical = fs::canonicalize(existing).map_err(io_error)?;
    for component in missing.iter().rev() {
        canonical.push(component);
    }
    Ok(canonical)
}

fn lexical_absolute(path: &Path) -> Result<PathBuf, BackupError> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(io_error)?.join(path)
    };
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    Ok(normalized)
}

fn validate_folder_prefix(prefix: &str) -> Result<(), BackupError> {
    if matches!(prefix, "memory" | "skills" | "artifacts") {
        Ok(())
    } else {
        Err(io_detail(
            "folder zip prefix must be memory, skills, or artifacts",
        ))
    }
}

fn validate_project_id(id: &str) -> Result<(), BackupError> {
    if !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        Ok(())
    } else {
        Err(io_detail("project id contains an unsafe character"))
    }
}

fn validate_blob_hash(hash: &str) -> Result<(), BackupError> {
    if hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(io_detail("blob hash must be 64 lowercase hex characters"))
    }
}

pub(crate) fn remove_if_exists(path: &Path) {
    drop(fs::remove_file(path));
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err supplies owned I/O errors, whose text is retained in the crate error."
)]
pub(crate) fn io_error(error: io::Error) -> BackupError {
    BackupError::Io {
        detail: error.to_string(),
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "map_err supplies the owned zip error from the writer."
)]
pub(crate) fn zip_error(error: zip::result::ZipError) -> BackupError {
    BackupError::Io {
        detail: error.to_string(),
    }
}

pub(crate) fn digest_hex(bytes: &[u8]) -> String {
    let mut digest = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        FmtWrite::write_fmt(&mut digest, format_args!("{byte:02x}"))
            .expect("writing a digest to a String cannot fail");
    }
    digest
}

fn io_detail(detail: &str) -> BackupError {
    BackupError::Io {
        detail: detail.to_owned(),
    }
}
