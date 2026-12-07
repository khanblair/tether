//! Creation of verified Tether backup files.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use zip::write::{FileOptions, SimpleFileOptions};
use zip::{CompressionMethod, ZipWriter};

use super::create_support::{
    PreparedInput, SourceFile, digest_hex, io_error, make_work_file, remove_if_exists,
    validate_inputs, zip_error,
};
use crate::crypt::{KdfParams, encrypt_with};
use crate::manifest::{BackupFile, BackupManifest, BackupProject, FORMAT, MANIFEST_PATH};
use crate::{BackupError, read};

const COPY_CHUNK_SIZE: usize = 65_536;

/// Inputs needed to create one backup file.
pub struct BackupInput {
    /// The app version recorded in the manifest.
    pub app_version: String,
    /// The database schema version recorded in the manifest.
    pub schema_version: u32,
    /// The creation time recorded in the manifest.
    pub created_at_ms: i64,
    /// A consistent database snapshot.
    pub database_snapshot: PathBuf,
    /// The private folders to include.
    pub folders: Vec<FolderInput>,
    /// Project archives to include.
    pub projects: Vec<ProjectInput>,
    /// Checkpoint blobs to include.
    pub blobs: Vec<BlobInput>,
}

/// A folder and its backup namespace.
pub struct FolderInput {
    /// The allowed top-level namespace, such as `memory`, `skills`, or `artifacts`.
    pub zip_prefix: String,
    /// The local folder to walk.
    pub path: PathBuf,
    /// Names skipped only when they occur directly below this folder.
    pub skip_top_level: Vec<String>,
}

/// A project archive and its manifest metadata.
pub struct ProjectInput {
    /// The project identifier.
    pub id: String,
    /// The project display name.
    pub name: String,
    /// The already-created project zip.
    pub zip: PathBuf,
}

/// A checkpoint blob and its content hash.
pub struct BlobInput {
    /// The lowercase SHA-256 blob hash.
    pub hash: String,
    /// The local blob file.
    pub path: PathBuf,
}

/// The result of creating a backup.
pub struct CreateReport {
    /// The final backup file size.
    pub bytes: u64,
    /// The number of manifest-listed files.
    pub files: u64,
    /// Whether the final backup is encrypted.
    pub encrypted: bool,
    /// The number of skipped symlinks.
    pub skipped_links: u64,
}

/// Receives progress and can stop a backup operation.
pub trait Progress {
    /// Reports bytes written from the input files.
    fn update(&self, done_bytes: u64, total_bytes: u64);
    /// Reports whether the caller asked the operation to stop.
    fn cancelled(&self) -> bool;
}

/// A progress sink that never cancels and ignores updates.
pub struct NoProgress;

impl Progress for NoProgress {
    fn update(&self, _done_bytes: u64, _total_bytes: u64) {}

    fn cancelled(&self) -> bool {
        false
    }
}

struct CreateOptions<'a> {
    work_dir: &'a Path,
    dest: &'a Path,
    passphrase: Option<&'a str>,
    progress: &'a dyn Progress,
    params: KdfParams,
}

/// Creates and verifies a backup file.
///
/// # Errors
///
/// Returns an error when an input is invalid, the destination exists, the operation is cancelled,
/// encryption fails, or the finished backup does not verify.
pub fn create(
    input: &BackupInput,
    work_dir: &Path,
    dest: &Path,
    passphrase: Option<&str>,
    progress: &dyn Progress,
) -> Result<CreateReport, BackupError> {
    create_with_params(
        input,
        work_dir,
        dest,
        passphrase,
        progress,
        KdfParams::default(),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "The crate-private test hook mirrors the public API and adds KDF parameters."
)]
pub(crate) fn create_with_params(
    input: &BackupInput,
    work_dir: &Path,
    dest: &Path,
    passphrase: Option<&str>,
    progress: &dyn Progress,
    params: KdfParams,
) -> Result<CreateReport, BackupError> {
    let prepared = validate_inputs(input, dest)?;
    let work_path = make_work_file(work_dir)?;
    let options = CreateOptions {
        work_dir,
        dest,
        passphrase,
        progress,
        params,
    };
    let result = create_at(input, &prepared, &work_path, &options);
    if result.is_err() {
        remove_if_exists(&work_path);
        remove_if_exists(dest);
    }
    result
}

fn create_at(
    input: &BackupInput,
    prepared: &PreparedInput,
    work_path: &Path,
    options: &CreateOptions<'_>,
) -> Result<CreateReport, BackupError> {
    let manifest = write_zip(input, prepared, work_path, options.progress)?;
    move_or_encrypt(work_path, options.dest, options.passphrase, options.params)?;
    if options.progress.cancelled() {
        return Err(BackupError::Cancelled);
    }
    read::verify(options.dest, options.work_dir, options.passphrase)?;
    let bytes = fs::metadata(options.dest).map_err(io_error)?.len();
    Ok(CreateReport {
        bytes,
        files: manifest.files.len() as u64,
        encrypted: options.passphrase.is_some(),
        skipped_links: prepared.skipped_links,
    })
}

fn write_zip(
    input: &BackupInput,
    prepared: &PreparedInput,
    work_path: &Path,
    progress: &dyn Progress,
) -> Result<BackupManifest, BackupError> {
    let file = OpenOptions::new()
        .write(true)
        .open(work_path)
        .map_err(io_error)?;
    let mut writer = ZipWriter::new(file);
    let mut files = Vec::with_capacity(prepared.sources.len());
    let mut projects = Vec::with_capacity(input.projects.len());
    let mut done_bytes = 0;
    for source in &prepared.sources {
        check_cancelled(progress)?;
        let file = write_source(
            &mut writer,
            source,
            progress,
            &mut done_bytes,
            prepared.total_bytes,
        )?;
        add_project(&mut projects, source, &file);
        files.push(file);
    }
    check_cancelled(progress)?;
    let manifest = BackupManifest {
        format: FORMAT,
        app_version: input.app_version.clone(),
        schema_version: input.schema_version,
        created_at_ms: input.created_at_ms,
        includes_checkpoints: !input.blobs.is_empty(),
        files,
        projects,
    };
    let json = manifest.to_json()?;
    writer
        .start_file(MANIFEST_PATH, file_options(CompressionMethod::Deflated))
        .map_err(zip_error)?;
    writer.write_all(json.as_bytes()).map_err(io_error)?;
    writer.finish().map_err(zip_error)?;
    Ok(manifest)
}

fn add_project(projects: &mut Vec<BackupProject>, source: &SourceFile, file: &BackupFile) {
    if let Some((id, name)) = &source.project {
        projects.push(BackupProject {
            id: id.clone(),
            name: name.clone(),
            file: file.path.clone(),
            bytes: file.bytes,
            sha256: file.sha256.clone(),
        });
    }
}

fn write_source(
    writer: &mut ZipWriter<File>,
    source: &SourceFile,
    progress: &dyn Progress,
    done_bytes: &mut u64,
    total_bytes: u64,
) -> Result<BackupFile, BackupError> {
    writer
        .start_file(&source.archive_path, file_options(source.method))
        .map_err(zip_error)?;
    let mut input = File::open(&source.source).map_err(io_error)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; COPY_CHUNK_SIZE];
    let mut bytes = 0;
    loop {
        check_cancelled(progress)?;
        let read = input.read(&mut buffer).map_err(io_error)?;
        if read == 0 {
            break;
        }
        writer.write_all(&buffer[..read]).map_err(io_error)?;
        hash.update(&buffer[..read]);
        bytes += read as u64;
        *done_bytes = done_bytes.saturating_add(read as u64);
        progress.update(*done_bytes, total_bytes);
    }
    Ok(BackupFile {
        path: source.archive_path.clone(),
        bytes,
        sha256: digest_hex(hash.finalize().as_ref()),
    })
}

fn move_or_encrypt(
    work_path: &Path,
    dest: &Path,
    passphrase: Option<&str>,
    params: KdfParams,
) -> Result<(), BackupError> {
    if let Some(passphrase) = passphrase {
        let output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)
            .map_err(io_error)?;
        let input = File::open(work_path).map_err(io_error)?;
        encrypt_with(input, output, passphrase, params)?;
        remove_file(work_path)?;
        return Ok(());
    }
    match fs::rename(work_path, dest) {
        Ok(()) => Ok(()),
        Err(rename_error) => {
            let copy_result = fs::copy(work_path, dest).map_err(io_error);
            if copy_result.is_err() {
                drop(rename_error);
            }
            copy_result?;
            remove_file(work_path)
        }
    }
}

fn file_options(method: CompressionMethod) -> SimpleFileOptions {
    FileOptions::default().compression_method(method)
}

fn check_cancelled(progress: &dyn Progress) -> Result<(), BackupError> {
    if progress.cancelled() {
        Err(BackupError::Cancelled)
    } else {
        Ok(())
    }
}

fn remove_file(path: &Path) -> Result<(), BackupError> {
    fs::remove_file(path).map_err(io_error)
}
