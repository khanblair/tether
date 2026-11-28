//! Git executable and library baseline tests.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use tempfile::TempDir;
use tether_linux::{BaselineError, verify_or_create};

fn tree() -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let rootfs = directory.path().join("linux/rootfs/alpine");
    for path in [
        "usr/bin",
        "usr/libexec/git-core",
        "usr/lib",
        "lib",
        "etc/ssl/certs",
    ] {
        fs::create_dir_all(rootfs.join(path)).unwrap();
    }
    for path in [
        "usr/bin/git",
        "usr/libexec/git-core/git",
        "usr/libexec/git-core/git-remote-https",
        "usr/libexec/git-core/git-remote-http",
        "lib/ld-musl-x86_64.so.1",
        "etc/ssl/certs/ca-certificates.crt",
        "usr/lib/libcurl.so.4.8.0",
    ] {
        fs::write(rootfs.join(path), path.as_bytes()).unwrap();
    }
    let linux_root = directory.path().join("linux");
    (directory, linux_root)
}

fn assert_changed(result: &Result<(), BaselineError>, path: &str) {
    match result {
        Err(BaselineError::Changed { path: actual }) => assert_eq!(actual, path),
        other => panic!("expected changed result, got {other:?}"),
    }
}

#[test]
fn first_use_creates_a_private_baseline_and_unchanged_tree_passes() {
    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    let metadata = fs::metadata(linux_root.join("git-baseline.json")).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
    verify_or_create(&linux_root).unwrap();
}

#[test]
fn modified_binary_and_library_are_changed() {
    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    fs::write(linux_root.join("rootfs/alpine/usr/bin/git"), b"modified").unwrap();
    assert_changed(&verify_or_create(&linux_root), "usr/bin/git");

    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    fs::write(
        linux_root.join("rootfs/alpine/usr/lib/libcurl.so.4.8.0"),
        b"modified",
    )
    .unwrap();
    assert_changed(&verify_or_create(&linux_root), "usr/lib/libcurl.so.4.8.0");
}

#[test]
fn deleted_and_new_monitored_files_are_changed() {
    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    fs::remove_file(linux_root.join("rootfs/alpine/usr/bin/git")).unwrap();
    assert_changed(&verify_or_create(&linux_root), "usr/bin/git");

    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    fs::write(linux_root.join("rootfs/alpine/usr/lib/libssl.so.3"), b"new").unwrap();
    assert_changed(&verify_or_create(&linux_root), "usr/lib/libssl.so.3");
}

#[cfg(unix)]
#[test]
fn outside_symlink_is_changed_and_baseline_symlink_is_refused() {
    use std::os::unix::fs::symlink;

    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("libcurl.so.4.8.0"), b"outside").unwrap();
    let library = linux_root.join("rootfs/alpine/usr/lib/libcurl.so.4.8.0");
    fs::remove_file(&library).unwrap();
    symlink(outside.path().join("libcurl.so.4.8.0"), &library).unwrap();
    assert_changed(&verify_or_create(&linux_root), "usr/lib/libcurl.so.4.8.0");

    fs::remove_file(linux_root.join("git-baseline.json")).unwrap();
    symlink(
        outside.path().join("libcurl.so.4.8.0"),
        linux_root.join("git-baseline.json"),
    )
    .unwrap();
    assert!(verify_or_create(&linux_root).is_err());
}
