use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tether_types::SessionId;

use crate::{BlobStore, SnapshotInput, Store};

fn blob_path(root: &Path, hash: &str) -> PathBuf {
    root.join("blobs").join(&hash[..2]).join(hash)
}

fn set_blob_age(root: &Path, hash: &str, age: Duration) {
    let modified = SystemTime::now() - age;
    File::options()
        .write(true)
        .open(blob_path(root, hash))
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

fn distinct_blobs(blobs: &BlobStore, count: usize) -> Vec<String> {
    let mut hashes = Vec::new();
    let mut number = 0;
    while hashes.len() < count {
        let hash = blobs.put(format!("snapshot-{number}").as_bytes()).unwrap();
        if hashes.iter().all(|old: &String| old[..2] != hash[..2]) {
            hashes.push(hash);
        }
        number += 1;
    }
    hashes
}

#[test]
fn unreferenced_blobs_are_removed_and_referenced_blobs_remain_readable() {
    let root = tempfile::tempdir().unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let hashes = distinct_blobs(&blobs, 3);
    let kept = hashes[0].clone();
    let removed = &hashes[1..];
    let bytes_freed: u64 = removed
        .iter()
        .map(|hash| {
            fs::metadata(root.path().join("blobs").join(&hash[..2]).join(hash))
                .unwrap()
                .len()
        })
        .sum();

    let report = blobs
        .prune_unreferenced(&HashSet::from([kept.clone()]), Duration::ZERO)
        .unwrap();

    assert_eq!(report.files_removed, 2);
    assert_eq!(report.bytes_freed, bytes_freed);
    assert_eq!(blobs.get(&kept).unwrap(), b"snapshot-0");
    for hash in removed {
        assert!(
            !root
                .path()
                .join("blobs")
                .join(&hash[..2])
                .join(hash)
                .exists()
        );
        assert!(!root.path().join("blobs").join(&hash[..2]).exists());
    }
}

#[test]
fn blob_pruning_skips_strangers_and_symlinks() {
    let root = tempfile::tempdir().unwrap();
    let blobs_root = root.path().join("blobs");
    let blobs = BlobStore::open(&blobs_root).unwrap();
    let prefix = blobs_root.join("ab");
    fs::create_dir_all(&prefix).unwrap();
    fs::write(prefix.join("not-a-hash"), b"keep").unwrap();
    fs::create_dir_all(
        prefix.join("0123456789012345678901234567890123456789012345678901234567890123"),
    )
    .unwrap();
    fs::create_dir_all(blobs_root.join("abc")).unwrap();
    fs::write(
        blobs_root
            .join("abc")
            .join("0123456789012345678901234567890123456789012345678901234567890123"),
        b"keep",
    )
    .unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let outside = root.path().join("outside");
        fs::write(&outside, b"keep").unwrap();
        symlink(
            &outside,
            prefix.join("0123456789012345678901234567890123456789012345678901234567890124"),
        )
        .unwrap();
    }

    blobs
        .prune_unreferenced(&HashSet::new(), Duration::ZERO)
        .unwrap();
    assert!(prefix.join("not-a-hash").exists());
    assert!(
        prefix
            .join("0123456789012345678901234567890123456789012345678901234567890123")
            .exists()
    );
    assert!(
        blobs_root
            .join("abc")
            .join("0123456789012345678901234567890123456789012345678901234567890123")
            .exists()
    );
    #[cfg(unix)]
    assert!(
        prefix
            .join("0123456789012345678901234567890123456789012345678901234567890124")
            .exists()
    );
}

#[test]
fn shared_checkpoint_blobs_stay_until_the_last_session_is_deleted() {
    let root = tempfile::tempdir().unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let mut store = Store::open_in_memory().unwrap();
    store
        .conn
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s1', 'p', 'openai', 'm', 'ask', 'idle', 1, 1),
                    ('s2', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
    let input = [SnapshotInput {
        path: "note.txt".into(),
        content: Some(b"shared".to_vec()),
    }];
    let first = store
        .save_checkpoint(&SessionId::new("s1"), None, &blobs, &input, 1)
        .unwrap();
    store
        .save_checkpoint(&SessionId::new("s2"), None, &blobs, &input, 2)
        .unwrap();
    let hash = first.files[0].blob_hash.clone().unwrap();

    store.delete_session(&SessionId::new("s1")).unwrap();
    assert!(store.referenced_blob_hashes().unwrap().contains(&hash));
    blobs
        .prune_unreferenced(&store.referenced_blob_hashes().unwrap(), Duration::ZERO)
        .unwrap();
    assert_eq!(blobs.get(&hash).unwrap(), b"shared");

    store.delete_session(&SessionId::new("s2")).unwrap();
    assert!(!store.referenced_blob_hashes().unwrap().contains(&hash));
    blobs
        .prune_unreferenced(&store.referenced_blob_hashes().unwrap(), Duration::ZERO)
        .unwrap();
    assert!(blobs.get(&hash).is_err());
}

#[test]
fn a_young_blob_is_kept_even_when_unreferenced() {
    let root = tempfile::tempdir().unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let hash = blobs.put(b"fresh snapshot").unwrap();

    let report = blobs
        .prune_unreferenced(&HashSet::new(), Duration::from_secs(3600))
        .unwrap();

    assert_eq!(report.files_removed, 0);
    assert_eq!(report.bytes_freed, 0);
    assert_eq!(blobs.get(&hash).unwrap(), b"fresh snapshot");
}

#[test]
fn an_old_unreferenced_blob_is_removed_after_the_grace_period() {
    let root = tempfile::tempdir().unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let hash = blobs.put(b"old snapshot").unwrap();
    set_blob_age(root.path(), &hash, Duration::from_secs(7200));

    let report = blobs
        .prune_unreferenced(&HashSet::new(), Duration::from_secs(3600))
        .unwrap();

    assert_eq!(report.files_removed, 1);
    assert!(!blob_path(root.path(), &hash).exists());
}

#[test]
fn putting_an_existing_blob_again_renews_its_age() {
    let root = tempfile::tempdir().unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    let hash = blobs.put(b"reused snapshot").unwrap();
    set_blob_age(root.path(), &hash, Duration::from_secs(7200));

    let again = blobs.put(b"reused snapshot").unwrap();
    assert_eq!(again, hash);
    let report = blobs
        .prune_unreferenced(&HashSet::new(), Duration::from_secs(3600))
        .unwrap();

    assert_eq!(report.files_removed, 0);
    assert_eq!(blobs.get(&hash).unwrap(), b"reused snapshot");
}
