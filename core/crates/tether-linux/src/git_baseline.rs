//! Host-side integrity checks for the guest Git executable and libraries.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::manifest::sha256_file;

// Git auth runs git, git-remote-https, and the host-bound askpass script.
// The script uses only /bin/sh builtins, so the shell and its resolved applet
// are the only extra guest programs in the token process tree.
const FIXED_FILES: &[&str] = &[
    "usr/bin/git",
    "usr/libexec/git-core/git",
    "usr/libexec/git-core/git-remote-https",
    "usr/libexec/git-core/git-remote-http",
    "bin/sh",
    "etc/ssl/certs/ca-certificates.crt",
];

// Alpine has one loader for the selected device architecture.
const OPTIONAL_FIXED_FILES: &[&str] = &["lib/ld-musl-aarch64.so.1", "lib/ld-musl-x86_64.so.1"];

const LIBRARY_PREFIXES: &[&str] = &[
    "libcurl.so",
    "libssl.so",
    "libcrypto.so",
    "libz.so",
    "libnghttp2.so",
    "libcares.so",
    "libbrotli",
    "libidn2.so",
    "libpsl.so",
    "libexpat.so",
    "libpcre2-8.so",
    "libunistring.so",
];
const MUSL_PATH_PREFIX: &str = "ld-musl-";
const MUSL_PATH_SUFFIX: &str = ".path";

mod monitored;
mod upgrade;
use monitored::{add_all_directory, add_matching_files};
use upgrade::{BASELINE_VERSION, StoredBaseline, check_upgrade};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A failure while checking the host-side Git baseline.
#[derive(Debug, PartialEq, Eq)]
pub enum BaselineError {
    /// A monitored file is missing, changed, or unsafe to follow.
    Changed {
        /// The monitored path.
        path: String,
    },
    /// The baseline or rootfs could not be read or written.
    Io(String),
    /// The baseline file did not contain a valid path-to-entry map.
    Invalid(String),
}

impl std::fmt::Display for BaselineError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Changed { path } => write!(formatter, "Git baseline changed: {path}"),
            Self::Io(message) => write!(formatter, "Git baseline storage failed: {message}"),
            Self::Invalid(message) => write!(formatter, "Git baseline is invalid: {message}"),
        }
    }
}

impl std::error::Error for BaselineError {}

/// Verifies the installed Git baseline or creates it on first use.
///
/// # Errors
/// Returns a changed, invalid, or unreadable baseline or monitored file.
pub fn verify_or_create(linux_root: &Path) -> Result<(), BaselineError> {
    let current = collect_current(linux_root)?;
    match read_baseline(linux_root)? {
        None => write_baseline(linux_root, &current),
        Some(stored) if stored.version == BASELINE_VERSION => compare(&stored.files, &current),
        Some(stored) if stored.version < BASELINE_VERSION => {
            check_upgrade(&stored.files, &current)?;
            write_baseline(linux_root, &current)
        }
        Some(_) => Err(BaselineError::Invalid(
            "Git baseline is from a newer app".into(),
        )),
    }
}

/// Replaces the installed Git baseline after a trusted setup or repair.
///
/// # Errors
/// Returns an error when the rootfs or baseline file cannot be read or written.
pub fn rewrite(linux_root: &Path) -> Result<(), BaselineError> {
    let current = collect_current(linux_root)?;
    write_baseline(linux_root, &current)
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct BaselineEntry {
    target: Option<String>,
    hash: String,
}

fn collect_current(linux_root: &Path) -> Result<BTreeMap<String, BaselineEntry>, BaselineError> {
    ensure_real_directory(linux_root, "Linux storage")?;
    let rootfs = linux_root.join("rootfs/alpine");
    ensure_real_directory(&rootfs, "Alpine rootfs")?;
    let rootfs =
        fs::canonicalize(&rootfs).map_err(|_| BaselineError::Io("resolve rootfs".into()))?;
    let mut files = BTreeMap::new();
    // This is a host-side bind file, not a guest rootfs file. It is created
    // from embedded bytes before the baseline is checked and before PRoot can
    // start, then its bytes are hashed as part of this collection.
    crate::proot::ensure_askpass(&linux_root.join("etc/tether-askpass"))
        .map_err(|_| BaselineError::Io("prepare askpass script".into()))?;
    for relative in FIXED_FILES {
        add_file(&rootfs, relative, true, &mut files)?;
    }
    for relative in OPTIONAL_FIXED_FILES {
        add_file(&rootfs, relative, false, &mut files)?;
    }
    for directory in ["usr/lib", "lib"] {
        add_matching_directory(&rootfs, directory, &mut files)?;
    }
    add_all_directory(&rootfs, "etc/ssl", &mut files)?;
    add_matching_files(&rootfs, "etc", &mut files)?;
    add_host_file(linux_root, "etc/tether-askpass", &mut files)?;
    Ok(files)
}

fn add_file(
    rootfs: &Path,
    relative: &str,
    required: bool,
    files: &mut BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    let Some(file) = resolve_file(rootfs, relative)? else {
        return if required {
            Err(changed(relative))
        } else {
            Ok(())
        };
    };
    let hash =
        sha256_file(&file.resolved).map_err(|_| BaselineError::Io("hash monitored file".into()))?;
    files.insert(
        relative.into(),
        BaselineEntry {
            target: file.target,
            hash,
        },
    );
    Ok(())
}

fn add_matching_directory(
    rootfs: &Path,
    relative_directory: &str,
    files: &mut BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    let directory = rootfs.join(relative_directory);
    match fs::symlink_metadata(&directory) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(changed(relative_directory));
        }
        Ok(_) => {
            return Err(BaselineError::Io(
                "library directory is not a directory".into(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(changed(relative_directory));
        }
        Err(_) => return Err(BaselineError::Io("inspect library directory".into())),
    }
    let entries =
        fs::read_dir(&directory).map_err(|_| BaselineError::Io("read library directory".into()))?;
    for entry in entries {
        let entry = entry.map_err(|_| BaselineError::Io("read library entry".into()))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !matches_library(name) {
            continue;
        }
        let relative = format!("{relative_directory}/{name}");
        add_file(rootfs, &relative, true, files)?;
    }
    Ok(())
}

fn add_host_file(
    linux_root: &Path,
    relative: &str,
    files: &mut BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    let path = linux_root.join(relative);
    let metadata = fs::symlink_metadata(&path).map_err(|_| changed(relative))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(changed(relative));
    }
    let hash = sha256_file(&path).map_err(|_| BaselineError::Io("hash askpass file".into()))?;
    files.insert(
        format!("@host/{relative}"),
        BaselineEntry { target: None, hash },
    );
    Ok(())
}

fn matches_library(name: &str) -> bool {
    LIBRARY_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix) && (*prefix != "libbrotli" || name.contains(".so")))
}

struct ResolvedFile {
    resolved: PathBuf,
    target: Option<String>,
}

fn resolve_file(rootfs: &Path, relative: &str) -> Result<Option<ResolvedFile>, BaselineError> {
    let path = rootfs.join(relative);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(BaselineError::Io("inspect monitored file".into())),
    };
    if !metadata.is_file() && !metadata.file_type().is_symlink() {
        return Err(changed(relative));
    }
    let target = if metadata.file_type().is_symlink() {
        let target = fs::read_link(&path).map_err(|_| changed(relative))?;
        Some(target.to_str().ok_or_else(|| changed(relative))?.into())
    } else {
        None
    };
    let resolve_from = target.as_deref().map_or_else(
        || path.clone(),
        |target| {
            let target = Path::new(target);
            if target.is_absolute() {
                rootfs.join(target.strip_prefix("/").unwrap_or(target))
            } else {
                path.parent().unwrap_or(rootfs).join(target)
            }
        },
    );
    let resolved = fs::canonicalize(resolve_from).map_err(|_| changed(relative))?;
    if !resolved.starts_with(rootfs) {
        return Err(changed(relative));
    }
    let resolved_metadata = fs::symlink_metadata(&resolved)
        .map_err(|_| BaselineError::Io("inspect resolved monitored file".into()))?;
    if !resolved_metadata.is_file() || resolved_metadata.file_type().is_symlink() {
        return Err(changed(relative));
    }
    Ok(Some(ResolvedFile { resolved, target }))
}

fn compare(
    expected: &BTreeMap<String, BaselineEntry>,
    current: &BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    if let Some(path) = current
        .keys()
        .find(|path| expected.get(*path) != current.get(*path))
    {
        return Err(changed(path));
    }
    if let Some(path) = expected.keys().find(|path| !current.contains_key(*path)) {
        return Err(changed(path));
    }
    Ok(())
}

fn read_baseline(linux_root: &Path) -> Result<Option<StoredBaseline>, BaselineError> {
    let path = baseline_path(linux_root);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(BaselineError::Io("inspect Git baseline".into())),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(BaselineError::Io(
            "Git baseline is not a regular file".into(),
        ));
    }
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o777 != 0o600 {
        return Err(BaselineError::Io(
            "Git baseline permissions are unsafe".into(),
        ));
    }
    let bytes = fs::read(path).map_err(|_| BaselineError::Io("read Git baseline".into()))?;
    upgrade::parse(&bytes).map(Some)
}

fn write_baseline(
    linux_root: &Path,
    current: &BTreeMap<String, BaselineEntry>,
) -> Result<(), BaselineError> {
    ensure_real_directory(linux_root, "Linux storage")?;
    let path = baseline_path(linux_root);
    if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(BaselineError::Io("Git baseline is a symlink".into()));
    }
    let temporary = linux_root.join(format!(
        "git-baseline.json.tmp-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let bytes = upgrade::to_bytes(current)?;
    let result = write_temporary(&temporary, &bytes).and_then(|()| {
        fs::rename(&temporary, &path).map_err(|_| BaselineError::Io("commit Git baseline".into()))
    });
    if result.is_err() {
        drop(fs::remove_file(&temporary));
    }
    result
}

fn write_temporary(path: &Path, bytes: &[u8]) -> Result<(), BaselineError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(path)
        .map_err(|_| BaselineError::Io("write Git baseline".into()))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| BaselineError::Io("write Git baseline".into()))
}

fn ensure_real_directory(path: &Path, label: &str) -> Result<(), BaselineError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| BaselineError::Io(format!("inspect {label}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(BaselineError::Io(format!("{label} is not a directory")));
    }
    Ok(())
}

fn baseline_path(linux_root: &Path) -> PathBuf {
    linux_root.join("git-baseline.json")
}

fn changed(path: &str) -> BaselineError {
    BaselineError::Changed { path: path.into() }
}
