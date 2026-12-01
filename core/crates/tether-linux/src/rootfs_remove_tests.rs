use std::fs;
use std::path::Path;

use tempfile::tempdir;

use crate::{LinuxError, RootfsManager, RootfsStatus};

fn write_fixture(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn removes_download_cache_files_and_keeps_cache_folder() {
    let temporary = tempdir().unwrap();
    let linux_root = temporary.path().join("linux");
    write_fixture(&linux_root.join("cache/image.tar.gz"), b"image");
    write_fixture(&linux_root.join("cache/image.tar.gz.part"), b"part");
    let manager = RootfsManager::new(&linux_root);

    let report = manager.remove_download_cache().unwrap();

    assert_eq!(report.bytes_freed, 9);
    assert_eq!(report.paths_removed, 2);
    assert!(linux_root.join("cache").is_dir());
    assert!(!linux_root.join("cache/image.tar.gz").exists());
    assert!(!linux_root.join("cache/image.tar.gz.part").exists());
}

#[test]
fn removes_previous_and_partial_roots() {
    let temporary = tempdir().unwrap();
    let linux_root = temporary.path().join("linux");
    write_fixture(&linux_root.join("rootfs/alpine.previous/file"), b"old");
    write_fixture(&linux_root.join("rootfs/alpine.partial/file"), b"part");
    write_fixture(&linux_root.join("rootfs/alpine/keep"), b"keep");
    let manager = RootfsManager::new(&linux_root);

    let report = manager.remove_previous_root().unwrap();

    assert_eq!(report.bytes_freed, 7);
    assert_eq!(report.paths_removed, 4);
    assert!(!linux_root.join("rootfs/alpine.previous").exists());
    assert!(!linux_root.join("rootfs/alpine.partial").exists());
    assert!(linux_root.join("rootfs/alpine/keep").exists());
}

#[test]
fn removes_all_linux_storage_and_status_is_not_installed() {
    let temporary = tempdir().unwrap();
    let linux_root = temporary.path().join("linux");
    write_fixture(&linux_root.join("rootfs/alpine/file"), b"one");
    write_fixture(&linux_root.join("rootfs/alpine.previous/file"), b"two2");
    write_fixture(&linux_root.join("rootfs/alpine.partial/file"), b"three");
    write_fixture(&linux_root.join("rootfs/alpine.json"), b"{}\n");
    write_fixture(&linux_root.join("cache/image.tar.gz"), b"cache!");
    write_fixture(&linux_root.join("tmp/file"), b"tmp");
    write_fixture(&linux_root.join("etc/hosts"), b"hosts");
    write_fixture(&linux_root.join("git-baseline.json"), b"baseline");
    write_fixture(&linux_root.join("other/file"), b"other");
    let manager = RootfsManager::new(&linux_root);

    let report = manager.remove_all().unwrap();

    assert_eq!(report.bytes_freed, 42);
    assert_eq!(report.paths_removed, 17);
    assert!(linux_root.is_dir());
    assert_eq!(manager.status().unwrap(), RootfsStatus::NotInstalled);
    assert_eq!(fs::read_dir(&linux_root).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn remove_all_unlinks_symlinks_without_touching_their_targets() {
    use std::os::unix::fs::symlink;

    let temporary = tempdir().unwrap();
    let outside = temporary.path().join("outside");
    write_fixture(&outside.join("important/file"), b"keep me");
    let linux_root = temporary.path().join("linux");
    fs::create_dir_all(&linux_root).unwrap();
    symlink(outside.join("important"), linux_root.join("rootfs-link")).unwrap();
    let manager = RootfsManager::new(&linux_root);

    let report = manager.remove_all().unwrap();

    assert_eq!(report.bytes_freed, 0);
    assert_eq!(report.paths_removed, 1);
    assert!(!linux_root.join("rootfs-link").exists());
    assert_eq!(
        fs::read(outside.join("important/file")).unwrap(),
        b"keep me"
    );
}

#[test]
fn invalid_linux_roots_are_rejected_without_touching_storage() {
    let temporary = tempdir().unwrap();
    let cases = [Path::new(""), Path::new("/"), Path::new("relative-linux")];

    for path in cases {
        let manager = RootfsManager::new(path);
        assert!(matches!(
            manager.remove_download_cache(),
            Err(LinuxError::Path(_))
        ));
        assert!(matches!(
            manager.remove_previous_root(),
            Err(LinuxError::Path(_))
        ));
        assert!(matches!(manager.remove_all(), Err(LinuxError::Path(_))));
        assert!(matches!(manager.disk_usage(), Err(LinuxError::Path(_))));
    }

    assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 0);
}

#[test]
fn disk_usage_reports_each_linux_storage_category() {
    let temporary = tempdir().unwrap();
    let linux_root = temporary.path().join("linux");
    write_fixture(&linux_root.join("rootfs/alpine/file"), b"root");
    write_fixture(&linux_root.join("rootfs/alpine.previous/file"), b"old");
    write_fixture(&linux_root.join("rootfs/alpine.partial/file"), b"partial");
    write_fixture(&linux_root.join("rootfs/alpine.json"), b"index");
    write_fixture(&linux_root.join("cache/image.tar.gz"), b"cache");
    write_fixture(&linux_root.join("cache/image.tar.gz.part"), b"part");
    write_fixture(&linux_root.join("tmp/file"), b"temporary");
    write_fixture(&linux_root.join("etc/hosts"), b"hosts");
    write_fixture(&linux_root.join("git-baseline.json"), b"baseline");
    let manager = RootfsManager::new(&linux_root);

    let usage = manager.disk_usage().unwrap();

    assert_eq!(usage.root_bytes, 4);
    assert_eq!(usage.cache_bytes, 9);
    assert_eq!(usage.previous_bytes, 10);
    assert_eq!(usage.other_bytes, 27);
}
