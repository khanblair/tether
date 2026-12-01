use std::fs;
use std::path::Path;

use tempfile::tempdir;

use crate::{PackError, PackUsage, packs_disk_usage, prune_old_versions, remove_pack};

fn write_fixture(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn removes_one_pack_version_and_keeps_other_packs() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/1.0.0/module.wasm"), b"wasm");
    write_fixture(&temporary.path().join("python/2.0.0/module.wasm"), b"keep");
    write_fixture(&temporary.path().join("ruby/1.0.0/module.wasm"), b"other");

    let report = remove_pack(temporary.path(), "python", Some("1.0.0")).unwrap();

    assert_eq!(report.bytes_freed, 4);
    assert_eq!(report.paths_removed, 2);
    assert!(!temporary.path().join("python/1.0.0").exists());
    assert!(temporary.path().join("python/2.0.0/module.wasm").exists());
    assert!(temporary.path().join("ruby/1.0.0/module.wasm").exists());
}

#[test]
fn removes_all_versions_for_one_pack() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/1.0.0/module.wasm"), b"one");
    write_fixture(&temporary.path().join("python/2.0.0/module.wasm"), b"two2");
    write_fixture(&temporary.path().join("ruby/1.0.0/module.wasm"), b"keep");

    let report = remove_pack(temporary.path(), "python", None).unwrap();

    assert_eq!(report.bytes_freed, 7);
    assert_eq!(report.paths_removed, 5);
    assert!(!temporary.path().join("python").exists());
    assert!(temporary.path().join("ruby/1.0.0/module.wasm").exists());
}

#[test]
fn rejects_invalid_pack_ids_and_versions() {
    let temporary = tempdir().unwrap();

    for id in ["../x", "a/b", ""] {
        assert!(matches!(
            remove_pack(temporary.path(), id, None),
            Err(PackError::Path { .. })
        ));
    }
    assert!(matches!(
        remove_pack(temporary.path(), "valid", Some("../x")),
        Err(PackError::Path { .. })
    ));
}

#[test]
fn prune_keeps_newest_semantic_version_and_removes_staging_leftovers() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/0.9.0/module"), b"123456789");
    write_fixture(
        &temporary.path().join("python/0.10.0/module"),
        b"0123456789",
    );
    write_fixture(&temporary.path().join("python/1.0.0/module"), b"1");
    write_fixture(
        &temporary.path().join("python/.0.10.0.tmp-1/module"),
        b"tmp",
    );
    write_fixture(&temporary.path().join("python/.0.9.0.old/module"), b"old!");

    let report = prune_old_versions(temporary.path()).unwrap();

    assert_eq!(report.bytes_freed, 26);
    assert_eq!(report.paths_removed, 8);
    assert!(temporary.path().join("python/1.0.0/module").exists());
    assert!(!temporary.path().join("python/0.9.0").exists());
    assert!(!temporary.path().join("python/0.10.0").exists());
    assert!(!temporary.path().join("python/.0.10.0.tmp-1").exists());
    assert!(!temporary.path().join("python/.0.9.0.old").exists());
}

#[test]
fn prune_compares_numeric_version_parts() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/0.9.0/module"), b"old");
    write_fixture(&temporary.path().join("python/0.10.0/module"), b"new");

    prune_old_versions(temporary.path()).unwrap();

    assert!(!temporary.path().join("python/0.9.0").exists());
    assert!(temporary.path().join("python/0.10.0/module").exists());
}

#[test]
fn prune_leaves_a_single_version_untouched() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/1.0.0/module"), b"keep");

    let report = prune_old_versions(temporary.path()).unwrap();

    assert_eq!(report, crate::RemoveReport::default());
    assert!(temporary.path().join("python/1.0.0/module").exists());
}

#[test]
fn prune_leaves_invalid_version_folder_alone() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("python/0.9.0/module"), b"old");
    write_fixture(&temporary.path().join("python/1.0.0/module"), b"new");
    write_fixture(&temporary.path().join("python/latest/module"), b"invalid");

    prune_old_versions(temporary.path()).unwrap();

    assert!(!temporary.path().join("python/0.9.0").exists());
    assert!(temporary.path().join("python/1.0.0/module").exists());
    assert!(temporary.path().join("python/latest/module").exists());
}

#[test]
fn reports_pack_usage_sorted_by_id_and_version() {
    let temporary = tempdir().unwrap();
    write_fixture(&temporary.path().join("zeta/1.0.0/module"), b"123");
    write_fixture(&temporary.path().join("alpha/0.10.0/module"), b"1234");
    write_fixture(&temporary.path().join("alpha/0.9.0/module"), b"12");

    let usage = packs_disk_usage(temporary.path()).unwrap();

    assert_eq!(
        usage,
        vec![
            PackUsage {
                id: "alpha".into(),
                version: "0.10.0".into(),
                bytes: 4,
            },
            PackUsage {
                id: "alpha".into(),
                version: "0.9.0".into(),
                bytes: 2,
            },
            PackUsage {
                id: "zeta".into(),
                version: "1.0.0".into(),
                bytes: 3,
            },
        ]
    );
}

#[cfg(unix)]
#[test]
fn pack_removal_unlinks_symlink_without_touching_target() {
    use std::os::unix::fs::symlink;

    let temporary = tempdir().unwrap();
    let outside = temporary.path().join("outside");
    write_fixture(&outside.join("module"), b"keep");
    fs::create_dir_all(temporary.path().join("python")).unwrap();
    symlink(&outside, temporary.path().join("python/1.0.0")).unwrap();

    let report = remove_pack(temporary.path(), "python", Some("1.0.0")).unwrap();

    assert_eq!(report.bytes_freed, 0);
    assert_eq!(report.paths_removed, 1);
    assert!(outside.join("module").exists());
}
