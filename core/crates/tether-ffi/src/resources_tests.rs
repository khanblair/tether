use std::fs;

use super::{bounded_size, parse_stat_cpu_ms, parse_status};

#[test]
fn parses_proc_status_values_in_kib() {
    let text = "Name:\ttether\nVmPeak:\t2048 kB\nVmRSS:\t1024 kB\nThreads:\t7\n";

    assert_eq!(parse_status(text), Some((1_048_576, 2_097_152, 7)));
}

#[test]
fn parses_proc_stat_user_and_system_ticks() {
    let text = "42 (tether worker) S 1 2 3 4 5 6 7 8 9 10 11 12 13";

    assert_eq!(parse_stat_cpu_ms(text, 100), Some(230));
}

#[test]
fn bounded_walk_counts_files_without_following_symlinks() {
    let temp = tempfile::tempdir().expect("temp directory");
    fs::create_dir(temp.path().join("nested")).expect("nested directory");
    fs::write(temp.path().join("nested/file"), b"1234").expect("file");
    #[cfg(unix)]
    std::os::unix::fs::symlink(temp.path().join("nested/file"), temp.path().join("link"))
        .expect("symlink");

    let (bytes, truncated) = bounded_size(temp.path());

    assert_eq!(bytes, 4);
    assert!(!truncated);
}
