use std::fs;

use super::{Hunk, HunkLine, RevertError, revert_hunk};

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn fixture(text: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!(
        "tether-workspace-edit-{}-{}",
        std::process::id(),
        ulid::Ulid::generate()
    ));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("file.txt"), text).unwrap();
    TempDir(dir)
}

fn hunk(new_start: u32, removed: &[&str], added: &[&str]) -> Hunk {
    let mut lines = removed
        .iter()
        .map(|line| HunkLine::Removed((*line).into()))
        .collect::<Vec<_>>();
    lines.extend(added.iter().map(|line| HunkLine::Added((*line).into())));
    Hunk {
        old_start: new_start,
        old_len: u32::try_from(removed.len()).unwrap(),
        new_start,
        new_len: u32::try_from(added.len()).unwrap(),
        lines,
    }
}

#[test]
fn undoing_one_of_three_hunks_keeps_the_other_two() {
    let dir = fixture("one\ntwo-new\nthree-new\nfour\nfive-new\nsix\n");
    let target = hunk(2, &["two"], &["two-new"]);
    let _ = revert_hunk(dir.path(), "file.txt", &target).unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("file.txt")).unwrap(),
        "one\ntwo\nthree-new\nfour\nfive-new\nsix\n"
    );
}

#[test]
fn preserves_crlf() {
    let dir = fixture("one\r\ntwo-new\r\nthree\r\n");
    let target = hunk(2, &["two"], &["two-new"]);
    revert_hunk(dir.path(), "file.txt", &target).unwrap();
    assert_eq!(
        fs::read(dir.path().join("file.txt")).unwrap(),
        b"one\r\ntwo\r\nthree\r\n"
    );
}

#[test]
fn changed_file_is_rejected_without_a_partial_write() {
    let dir = fixture("one\ntwo-changed\nthree\n");
    let target = hunk(2, &["two"], &["two-new"]);
    assert!(matches!(
        revert_hunk(dir.path(), "file.txt", &target),
        Err(RevertError::HunkDoesNotMatch)
    ));
    assert_eq!(
        fs::read_to_string(dir.path().join("file.txt")).unwrap(),
        "one\ntwo-changed\nthree\n"
    );
}

#[test]
fn matches_at_file_start_and_end() {
    let dir = fixture("start-new\nmiddle\nend-new\n");
    revert_hunk(dir.path(), "file.txt", &hunk(1, &["start"], &["start-new"])).unwrap();
    revert_hunk(dir.path(), "file.txt", &hunk(3, &["end"], &["end-new"])).unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("file.txt")).unwrap(),
        "start\nmiddle\nend\n"
    );
}

#[test]
fn new_file_hunk_deletes_only_an_exact_file() {
    let dir = fixture("created\n");
    let target = Hunk {
        old_start: 0,
        old_len: 0,
        new_start: 1,
        new_len: 1,
        lines: vec![HunkLine::Added("created".into())],
    };
    let outcome = revert_hunk(dir.path(), "file.txt", &target).unwrap();
    assert!(outcome.deleted);
    assert!(!dir.path().join("file.txt").exists());
}

#[test]
fn new_file_hunk_preserves_later_edits() {
    let dir = fixture("created\n");
    let target = hunk(1, &[], &["created"]);
    fs::write(dir.path().join("file.txt"), "created\nlater edit\n").unwrap();
    assert!(matches!(
        revert_hunk(dir.path(), "file.txt", &target),
        Err(RevertError::HunkDoesNotMatch)
    ));
    assert_eq!(
        fs::read(dir.path().join("file.txt")).unwrap(),
        b"created\nlater edit\n"
    );
}

#[test]
fn empty_new_file_hunk_deletes_empty_file() {
    let dir = fixture("");
    let outcome = revert_hunk(dir.path(), "file.txt", &hunk(1, &[], &[])).unwrap();
    assert!(outcome.deleted);
    assert!(!dir.path().join("file.txt").exists());
}

#[test]
fn new_file_hunk_without_trailing_newline_deletes_unchanged_file() {
    let dir = fixture("created");
    let outcome = revert_hunk(dir.path(), "file.txt", &hunk(1, &[], &["created"])).unwrap();
    assert!(outcome.deleted);
    assert!(!dir.path().join("file.txt").exists());
}

#[test]
fn refuses_path_escape() {
    let dir = fixture("text\n");
    let target = hunk(1, &["old"], &["text"]);
    assert!(matches!(
        revert_hunk(dir.path(), "../file.txt", &target),
        Err(RevertError::InvalidPath)
    ));
}
