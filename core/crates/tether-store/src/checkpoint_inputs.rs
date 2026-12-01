//! Validation and blob capture for checkpoint inputs.

use std::collections::HashSet;
use std::path::{Component, Path};

use crate::StoreError;
use crate::checkpoints::{BlobStore, CheckpointFile, SnapshotInput};

pub(crate) fn checkpoint_files(
    blobs: &BlobStore,
    snapshots: &[SnapshotInput],
) -> Result<Vec<CheckpointFile>, StoreError> {
    let mut seen = HashSet::new();
    let mut files = Vec::with_capacity(snapshots.len());
    for snapshot in snapshots {
        if !valid_path(&snapshot.path) || !seen.insert(&snapshot.path) {
            return Err(StoreError::InvalidCheckpointPath);
        }
        let blob_hash = snapshot
            .content
            .as_deref()
            .map(|content| blobs.put(content))
            .transpose()?;
        files.push(CheckpointFile {
            path: snapshot.path.clone(),
            existed: blob_hash.is_some(),
            blob_hash,
            pruned: false,
        });
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

fn valid_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(name) if name != ".git"))
}
