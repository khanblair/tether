//! Private storage and validation for session image attachments.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tether_engine::ImageAttachment;
use tether_types::Support;

use crate::{SessionRuntimeError, sessions::ImageInput};

const MAX_IMAGES: usize = 4;
const ANTHROPIC_LIMIT: usize = 5 * 1024 * 1024;
const DEFAULT_LIMIT: usize = 20 * 1024 * 1024;

pub(crate) fn stage(
    root: &Path,
    session_id: &str,
    provider: tether_types::Provider,
    support: Support,
    images: &[ImageInput],
) -> Result<Vec<ImageAttachment>, SessionRuntimeError> {
    if images.len() > MAX_IMAGES {
        return Err(SessionRuntimeError::TooManyImages);
    }
    if !images.is_empty() && support != Support::Yes {
        return Err(SessionRuntimeError::ImagesNotSupported);
    }
    let limit = image_limit(provider);
    let folder = root.join(session_id);
    fs::create_dir_all(&folder).map_err(|_| SessionRuntimeError::AttachmentUnavailable)?;
    images
        .iter()
        .map(|image| stage_one(&folder, limit, image))
        .collect()
}

fn stage_one(
    folder: &Path,
    limit: usize,
    image: &ImageInput,
) -> Result<ImageAttachment, SessionRuntimeError> {
    let extension = extension_for(&image.mime).ok_or(SessionRuntimeError::UnsupportedImageType)?;
    if image.bytes.len() > limit {
        return Err(SessionRuntimeError::ImageTooLarge {
            limit_bytes: limit as u64,
        });
    }
    let hash = Sha256::digest(&image.bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<String>>()
        .concat();
    let path = folder.join(format!("{hash}.{extension}"));
    if !path.exists() {
        write_private(&path, &image.bytes)
            .map_err(|_| SessionRuntimeError::AttachmentUnavailable)?;
    }
    Ok(ImageAttachment {
        blob_hash: hash,
        media_type: image.mime.clone(),
    })
}

fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let result = (|| {
        let mut file = private_file(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        File::open(path.parent().unwrap_or_else(|| Path::new(".")))?.sync_all()
    })();
    if result.is_err() {
        drop(fs::remove_file(&temporary));
    }
    result
}

#[cfg(unix)]
fn private_file(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn private_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

pub(crate) fn path(root: &Path, session_id: &str, hash: &str, mime: &str) -> PathBuf {
    root.join(session_id)
        .join(format!("{hash}.{}", extension_for(mime).unwrap_or("bin")))
}

fn image_limit(provider: tether_types::Provider) -> usize {
    match provider {
        tether_types::Provider::Anthropic => ANTHROPIC_LIMIT,
        _ => DEFAULT_LIMIT,
    }
}

fn extension_for(mime: &str) -> Option<&'static str> {
    match mime {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpeg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn staging_deduplicates_by_sha256_and_keeps_private_mode() {
        let root = tempfile::tempdir().unwrap();
        let images = vec![ImageInput {
            mime: "image/png".into(),
            bytes: b"png-bytes".to_vec(),
        }];
        let staged = stage(
            root.path(),
            "session",
            tether_types::Provider::OpenAi,
            Support::Yes,
            &images,
        )
        .unwrap();
        let path = path(root.path(), "session", &staged[0].blob_hash, "image/png");
        assert_eq!(std::fs::read(&path).unwrap(), b"png-bytes");
        #[cfg(unix)]
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn staging_rejects_unsupported_models_before_writing_images() {
        let root = tempfile::tempdir().unwrap();
        let error = stage(
            root.path(),
            "session",
            tether_types::Provider::OpenAi,
            Support::No,
            &[ImageInput {
                mime: "image/png".into(),
                bytes: vec![1],
            }],
        )
        .unwrap_err();
        assert!(matches!(error, SessionRuntimeError::ImagesNotSupported));
        assert!(!root.path().join("session").exists());
    }
}
