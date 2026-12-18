//! Inspection, verification, and extraction of Tether backup files.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use zip::ZipArchive;
use zip::read::ZipFile;

use crate::crypt::{decrypt, is_encrypted};
use crate::manifest::{BackupFile, BackupManifest, MANIFEST_PATH};
use crate::read_copy::{
    ExtractionBudget, MAX_EXTRACTED_BYTES, copy_entry, hash_entry, validate_manifest_size,
};
use crate::{BackupError, manifest};

const MAX_ENTRIES: usize = 100_000;
const MAX_JSON_BYTES: u64 = 8 * 1024 * 1024;

/// A validated backup manifest and its encryption state.
pub struct BackupSummary {
    /// The backup manifest.
    pub manifest: BackupManifest,
    /// Whether the source backup was encrypted.
    pub encrypted: bool,
}

/// Reads and validates only the manifest in a backup.
///
/// # Errors
///
/// Returns an error when the file is not a backup, decryption fails, or its manifest is invalid.
pub fn inspect(
    path: &Path,
    work_dir: &Path,
    passphrase: Option<&str>,
) -> Result<BackupSummary, BackupError> {
    with_plain_zip(path, work_dir, passphrase, |plain_path, encrypted| {
        let manifest = read_manifest(plain_path)?;
        Ok(BackupSummary {
            manifest,
            encrypted,
        })
    })
}

/// Verifies every manifest-listed file and rejects unlisted zip entries.
///
/// # Errors
///
/// Returns an error when the file is not a backup, decryption fails, or its contents do not match
/// the manifest.
pub fn verify(
    path: &Path,
    work_dir: &Path,
    passphrase: Option<&str>,
) -> Result<BackupSummary, BackupError> {
    with_plain_zip(path, work_dir, passphrase, |plain_path, encrypted| {
        let file = File::open(plain_path).map_err(io_error)?;
        let mut archive = open_archive(file)?;
        let manifest = read_manifest_from_archive(&mut archive)?;
        validate_manifest_size(&manifest, MAX_EXTRACTED_BYTES)?;
        let entries = index_entries(&mut archive, &manifest)?;
        let mut budget = ExtractionBudget::new(MAX_EXTRACTED_BYTES);
        for file in &manifest.files {
            let index = entries
                .get(&file.path)
                .copied()
                .ok_or_else(|| corrupt("manifest file is missing from the zip"))?;
            let mut entry = archive.by_index(index).map_err(zip_error)?;
            verify_entry(&mut entry, file, &mut budget)?;
        }
        Ok(BackupSummary {
            manifest,
            encrypted,
        })
    })
}

/// Verifies and extracts a backup below `dest_dir`.
///
/// # Errors
///
/// Returns an error when the file is not a backup, decryption fails, the contents do not match the
/// manifest, or extraction would overwrite a file.
pub fn extract(
    path: &Path,
    work_dir: &Path,
    passphrase: Option<&str>,
    dest_dir: &Path,
    only_projects: Option<&[String]>,
) -> Result<BackupSummary, BackupError> {
    with_plain_zip(path, work_dir, passphrase, |plain_path, encrypted| {
        extract_plain(plain_path, encrypted, dest_dir, only_projects)
    })
}

fn extract_plain(
    path: &Path,
    encrypted: bool,
    dest_dir: &Path,
    only_projects: Option<&[String]>,
) -> Result<BackupSummary, BackupError> {
    let file = File::open(path).map_err(io_error)?;
    let mut archive = open_archive(file)?;
    let manifest = read_manifest_from_archive(&mut archive)?;
    validate_manifest_size(&manifest, MAX_EXTRACTED_BYTES)?;
    let entries = index_entries(&mut archive, &manifest)?;
    fs::create_dir_all(dest_dir).map_err(io_error)?;
    let mut budget = ExtractionBudget::new(MAX_EXTRACTED_BYTES);
    for file in &manifest.files {
        if should_skip_project(file, &manifest, only_projects) {
            continue;
        }
        let index = entries
            .get(&file.path)
            .copied()
            .ok_or_else(|| corrupt("manifest file is missing from the zip"))?;
        extract_entry(&mut archive, index, file, dest_dir, &mut budget)?;
    }
    Ok(BackupSummary {
        manifest,
        encrypted,
    })
}

fn should_skip_project(
    file: &BackupFile,
    manifest: &BackupManifest,
    only_projects: Option<&[String]>,
) -> bool {
    let Some(projects) = only_projects else {
        return false;
    };
    manifest
        .projects
        .iter()
        .find(|project| project.file == file.path)
        .is_some_and(|project| !projects.iter().any(|id| id == &project.id))
}

fn verify_entry<R: Read + ?Sized>(
    entry: &mut ZipFile<'_, R>,
    expected: &BackupFile,
    budget: &mut ExtractionBudget,
) -> Result<(), BackupError> {
    let (bytes, sha256) = hash_entry(entry, expected.bytes, budget)?;
    if bytes != expected.bytes || sha256 != expected.sha256 {
        return Err(corrupt(
            "backup file size or SHA-256 does not match the manifest",
        ));
    }
    Ok(())
}

fn extract_entry(
    archive: &mut ZipArchive<File>,
    index: usize,
    expected: &BackupFile,
    dest_dir: &Path,
    budget: &mut ExtractionBudget,
) -> Result<(), BackupError> {
    if !manifest::is_safe_relative_path(&expected.path) {
        return Err(corrupt("backup file path is unsafe"));
    }
    let destination = dest_dir.join(&expected.path);
    let parent = destination
        .parent()
        .ok_or_else(|| corrupt("backup file has no destination parent"))?;
    fs::create_dir_all(parent).map_err(io_error)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .map_err(io_error)?;
    let result = write_and_hash_entry(archive, index, expected, &mut output, budget);
    if result.is_err() {
        ignore_cleanup(fs::remove_file(&destination).map_err(io_error));
    }
    result
}

fn write_and_hash_entry(
    archive: &mut ZipArchive<File>,
    index: usize,
    expected: &BackupFile,
    output: &mut File,
    budget: &mut ExtractionBudget,
) -> Result<(), BackupError> {
    let mut entry = archive.by_index(index).map_err(zip_error)?;
    let (bytes, sha256) = copy_entry(&mut entry, expected.bytes, output, budget)?;
    if bytes != expected.bytes || sha256 != expected.sha256 {
        return Err(corrupt(
            "backup file size or SHA-256 does not match the manifest",
        ));
    }
    output.flush().map_err(io_error)
}

fn read_manifest(path: &Path) -> Result<BackupManifest, BackupError> {
    let file = File::open(path).map_err(io_error)?;
    let mut archive = open_archive(file)?;
    read_manifest_from_archive(&mut archive)
}

fn read_manifest_from_archive(
    archive: &mut ZipArchive<File>,
) -> Result<BackupManifest, BackupError> {
    if archive.len() > MAX_ENTRIES {
        return Err(corrupt("backup contains too many zip entries"));
    }
    let mut manifest_index = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(zip_error)?;
        if entry.name().map_err(zip_error)?.as_ref() == MANIFEST_PATH
            && manifest_index.replace(index).is_some()
        {
            return Err(corrupt("backup contains duplicate manifests"));
        }
    }
    let index = manifest_index.ok_or(BackupError::NotABackup)?;
    let mut entry = archive.by_index(index).map_err(zip_error)?;
    if entry.size() > MAX_JSON_BYTES {
        return Err(BackupError::InvalidManifest {
            detail: "manifest JSON is too large".to_owned(),
        });
    }
    let mut bytes = Vec::new();
    let mut limited = (&mut entry).take(MAX_JSON_BYTES + 1);
    limited.read_to_end(&mut bytes).map_err(zip_io_error)?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(BackupError::InvalidManifest {
            detail: "manifest JSON is too large".to_owned(),
        });
    }
    let text = String::from_utf8(bytes).map_err(|error| BackupError::InvalidManifest {
        detail: error.to_string(),
    })?;
    BackupManifest::from_json(&text)
}

fn index_entries(
    archive: &mut ZipArchive<File>,
    manifest: &BackupManifest,
) -> Result<HashMap<String, usize>, BackupError> {
    if archive.len() > MAX_ENTRIES {
        return Err(corrupt("backup contains too many zip entries"));
    }
    let paths: HashSet<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    let mut entries = HashMap::with_capacity(manifest.files.len());
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(zip_error)?;
        let name = entry.name().map_err(zip_error)?;
        if name.as_ref() == MANIFEST_PATH {
            continue;
        }
        if !paths.contains(name.as_ref()) {
            return Err(corrupt("backup contains an unlisted zip entry"));
        }
        if entries.insert(name.into_owned(), index).is_some() {
            return Err(corrupt("backup contains a duplicate file entry"));
        }
    }
    Ok(entries)
}

fn with_plain_zip<T>(
    path: &Path,
    work_dir: &Path,
    passphrase: Option<&str>,
    operation: impl FnOnce(&Path, bool) -> Result<T, BackupError>,
) -> Result<T, BackupError> {
    let encrypted = is_encrypted_prefix(path)?;
    let temporary = if encrypted {
        let passphrase = passphrase.ok_or(BackupError::PassphraseRequired)?;
        Some(decrypt_to_work(path, work_dir, passphrase)?)
    } else {
        None
    };
    let plain_path = temporary.as_deref().unwrap_or(path);
    let result = operation(plain_path, encrypted);
    let cleanup = temporary.map_or(Ok(()), |temporary| {
        fs::remove_file(temporary).map_err(io_error)
    });
    match result {
        Ok(value) => cleanup.map(|()| value),
        Err(error) => {
            ignore_cleanup(cleanup);
            Err(error)
        }
    }
}

fn is_encrypted_prefix(path: &Path) -> Result<bool, BackupError> {
    let mut file = File::open(path).map_err(io_error)?;
    let mut prefix = [0; 6];
    let read = file.read(&mut prefix).map_err(io_error)?;
    Ok(is_encrypted(&prefix[..read]))
}

fn decrypt_to_work(path: &Path, work_dir: &Path, passphrase: &str) -> Result<PathBuf, BackupError> {
    fs::create_dir_all(work_dir).map_err(io_error)?;
    let temporary = crate::create_support::make_read_work_path(work_dir)?;
    let result = decrypt_file(path, &temporary, passphrase);
    if result.is_err() {
        ignore_cleanup(fs::remove_file(&temporary).map_err(io_error));
    }
    result.map(|()| temporary)
}

fn decrypt_file(path: &Path, temporary: &Path, passphrase: &str) -> Result<(), BackupError> {
    let input = File::open(path).map_err(io_error)?;
    let output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)
        .map_err(io_error)?;
    decrypt(input, output, passphrase)
}

fn open_archive(file: File) -> Result<ZipArchive<File>, BackupError> {
    ZipArchive::new(file).map_err(|_| BackupError::NotABackup)
}

pub(crate) fn corrupt(_detail: &str) -> BackupError {
    BackupError::Corrupt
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

fn zip_error(_error: zip::result::ZipError) -> BackupError {
    BackupError::Corrupt
}

pub(crate) fn zip_io_error(_error: io::Error) -> BackupError {
    BackupError::Corrupt
}

fn ignore_cleanup(result: Result<(), BackupError>) {
    drop(result);
}
