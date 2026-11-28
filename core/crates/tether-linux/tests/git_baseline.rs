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
        "bin",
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
        "bin/busybox",
        "lib/ld-musl-x86_64.so.1",
        "etc/ssl/certs/ca-certificates.crt",
        "usr/lib/libcurl.so.4.8.0",
    ] {
        fs::write(rootfs.join(path), path.as_bytes()).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink("busybox", rootfs.join("bin/sh")).unwrap();
    let linux_root = directory.path().join("linux");
    fs::create_dir_all(linux_root.join("etc")).unwrap();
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
    let baseline: serde_json::Value =
        serde_json::from_slice(&fs::read(linux_root.join("git-baseline.json")).unwrap()).unwrap();
    assert_eq!(baseline["bin/sh"]["target"], "busybox");
    assert!(baseline["bin/sh"]["hash"].as_str().is_some());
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

#[cfg(unix)]
#[test]
fn shell_link_target_and_resolved_bytes_are_changed() {
    use std::os::unix::fs::symlink;

    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    let rootfs = linux_root.join("rootfs/alpine");
    fs::write(rootfs.join("bin/busybox"), b"changed busybox").unwrap();
    assert_changed(&verify_or_create(&linux_root), "bin/sh");

    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    let shell = linux_root.join("rootfs/alpine/bin/sh");
    fs::remove_file(&shell).unwrap();
    symlink("../usr/bin/git", shell).unwrap();
    assert_changed(&verify_or_create(&linux_root), "bin/sh");
}

#[test]
fn changed_askpass_script_is_reported() {
    let (_directory, linux_root) = tree();
    verify_or_create(&linux_root).unwrap();
    fs::write(linux_root.join("etc/tether-askpass"), b"changed script").unwrap();
    assert_changed(&verify_or_create(&linux_root), "@host/etc/tether-askpass");
}

#[cfg(unix)]
#[test]
fn outside_shell_link_is_refused() {
    use std::os::unix::fs::symlink;

    let (_directory, linux_root) = tree();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("busybox"), b"outside").unwrap();
    let shell = linux_root.join("rootfs/alpine/bin/sh");
    fs::remove_file(&shell).unwrap();
    symlink(outside.path().join("busybox"), shell).unwrap();
    assert_changed(&verify_or_create(&linux_root), "bin/sh");
}

#[test]
fn missing_shell_fails_baseline_creation() {
    let (_directory, linux_root) = tree();
    fs::remove_file(linux_root.join("rootfs/alpine/bin/sh")).unwrap();
    assert_changed(&verify_or_create(&linux_root), "bin/sh");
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
