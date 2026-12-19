use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::file_index::{PARALLEL_MIN_FILES, merge_results};
use crate::{FileIndex, PathGuard, SearchHit};

/// Enough files that `grep` takes the parallel path.
const PARALLEL_FILE_COUNT: usize = PARALLEL_MIN_FILES + 50;
/// Every file whose index is a multiple of this holds the needle.
const MATCH_EVERY: usize = 7;
const NEEDLE: &str = "needle";

#[test]
fn scan_glob_and_grep_respect_root_ignore() {
    let root = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.join("src/main.rs"), "first\nneedle\n").unwrap();
    fs::write(root.join("debug.log"), "needle\n").unwrap();
    fs::write(root.join(".git/config"), "needle\n").unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    assert_eq!(index.glob("*.rs").len(), 1);
    assert!(index.is_ignored(std::path::Path::new("debug.log")));
    assert!(index.is_ignored(std::path::Path::new(".git/config")));
    assert!(!index.is_ignored(std::path::Path::new("src/main.rs")));
    let hits = index.grep("needle", 1).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path.to_string_lossy(), "src/main.rs");
    assert_eq!(hits[0].line, 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scan_excludes_git_metadata_inside_nested_checkouts() {
    let root = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    fs::create_dir_all(root.join("vendor/repo/.git")).unwrap();
    fs::write(root.join("vendor/repo/.git/config"), "needle\n").unwrap();
    fs::write(root.join("vendor/repo/source.rs"), "needle\n").unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    assert_eq!(index.glob("*").len(), 1);
    assert_eq!(index.grep("needle", 10).unwrap().len(), 1);
    assert_eq!(
        index.files()[0].path.to_string_lossy(),
        "vendor/repo/source.rs"
    );
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn scan_ignores_external_gitignore_symlink() {
    use std::os::unix::fs::symlink;

    let fixture = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    let root = fixture.join("workspace");
    fs::create_dir(&fixture).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("secret.txt"), "visible").unwrap();
    fs::write(fixture.join("outside-ignore"), "secret.txt\n").unwrap();
    symlink(fixture.join("outside-ignore"), root.join(".gitignore")).unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    assert_eq!(
        index
            .files()
            .iter()
            .map(|file| file.path.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        ["secret.txt"]
    );
    fs::remove_file(root.join(".gitignore")).unwrap();
    fs::write(root.join(".gitignore"), "secret.txt\n").unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    assert_eq!(
        index
            .files()
            .iter()
            .map(|file| file.path.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        [".gitignore"]
    );
    fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn grep_skips_binary_and_keeps_later_text_hits() {
    let root = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.bin"), [0xff, 0xfe, 0x00]).unwrap();
    fs::write(root.join("b.txt"), "first\nneedle\n").unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    assert_eq!(
        index.grep("needle", 10).unwrap(),
        [SearchHit {
            path: "b.txt".into(),
            line: 2,
            text: "needle".into()
        }]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn is_ignored_resolves_folders_against_the_project_root() {
    let root = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    fs::create_dir_all(root.join("src/nested")).unwrap();
    fs::create_dir_all(root.join("out/deep")).unwrap();
    fs::create_dir_all(root.join("empty")).unwrap();
    fs::write(root.join(".gitignore"), "out/\n").unwrap();
    fs::write(root.join("src/nested/lib.rs"), "x\n").unwrap();
    fs::write(root.join("out/deep/a.bin"), "x\n").unwrap();
    let index = FileIndex::scan(PathGuard::new(&root).unwrap()).unwrap();
    let ignored = |path: &str| index.is_ignored(std::path::Path::new(path));
    assert!(!ignored("src"));
    assert!(!ignored("src/nested"));
    assert!(!ignored("empty"));
    assert!(ignored("out"));
    assert!(ignored("out/deep"));
    assert!(ignored("out/deep/a.bin"));
    assert!(!ignored("missing"));
    fs::remove_dir_all(root).unwrap();
}

/// Creates an empty workspace folder under the system temp folder.
fn fixture_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("tether-index-{}", ulid::Ulid::generate()));
    fs::create_dir_all(&root).unwrap();
    root
}

/// Writes `count` files named `file-NNNN.txt`. Matching files hold two needle lines.
fn write_fixture(root: &Path, count: usize) {
    for index in 0..count {
        let body = if index % MATCH_EVERY == 0 {
            format!("{NEEDLE} a {index}\n{NEEDLE} b {index}\n")
        } else {
            format!("plain {index}\n")
        };
        fs::write(root.join(format!("file-{index:04}.txt")), body).unwrap();
    }
}

fn scan(root: &Path) -> FileIndex {
    FileIndex::scan(PathGuard::new(root).unwrap()).unwrap()
}

/// Path of the file outside the workspace that the symlink tests point at.
fn outside_path(root: &Path) -> PathBuf {
    root.with_extension("outside")
}

/// Replaces a workspace file with a symlink to a file outside the workspace.
/// Call this after the scan, so the index still lists the file.
#[cfg(unix)]
fn replace_with_outside_symlink(root: &Path, name: &str) {
    use std::os::unix::fs::symlink;

    fs::write(outside_path(root), "needle outside\n").unwrap();
    fs::remove_file(root.join(name)).unwrap();
    symlink(outside_path(root), root.join(name)).unwrap();
}

#[test]
fn parallel_grep_matches_sequential_for_several_limits() {
    let root = fixture_root();
    write_fixture(&root, PARALLEL_FILE_COUNT);
    let index = scan(&root);
    let total = index.grep_sequential(NEEDLE, usize::MAX).unwrap().len();
    for limit in [1, 5, 50, total, total + 1000] {
        let parallel = index.grep(NEEDLE, limit).unwrap();
        let sequential = index.grep_sequential(NEEDLE, limit).unwrap();
        assert_eq!(parallel, sequential, "limit {limit}");
        assert_eq!(parallel.len(), limit.min(total), "limit {limit}");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn parallel_grep_keeps_index_order_and_stops_at_limit_across_chunks() {
    let root = fixture_root();
    write_fixture(&root, PARALLEL_FILE_COUNT);
    let index = scan(&root);
    // 44 matching files hold 88 hits. The 87th hit is the first line of file 301.
    let hits = index.grep(NEEDLE, 87).unwrap();
    assert_eq!(hits.len(), 87);
    assert_eq!(hits.last().unwrap().text, format!("{NEEDLE} a 301"));
    let paths: Vec<String> = hits
        .iter()
        .map(|hit| hit.path.to_string_lossy().into_owned())
        .collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn parallel_grep_skips_invalid_utf8_file_and_finds_the_rest() {
    let root = fixture_root();
    write_fixture(&root, PARALLEL_FILE_COUNT);
    fs::write(root.join("file-0000.txt"), b"needle \xff\nneedle\n").unwrap();
    let index = scan(&root);
    let hits = index.grep(NEEDLE, usize::MAX).unwrap();
    assert!(
        hits.iter()
            .all(|hit| hit.path != Path::new("file-0000.txt"))
    );
    assert!(
        hits.iter()
            .any(|hit| hit.path == Path::new("file-0007.txt"))
    );
    assert_eq!(hits, index.grep_sequential(NEEDLE, usize::MAX).unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn parallel_grep_returns_error_for_file_before_limit() {
    let root = fixture_root();
    write_fixture(&root, PARALLEL_FILE_COUNT);
    let index = scan(&root);
    replace_with_outside_symlink(&root, "file-0000.txt");
    assert!(index.grep(NEEDLE, 1).is_err());
    assert!(index.grep(NEEDLE, 1000).is_err());
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(outside_path(&root)).unwrap();
}

#[cfg(unix)]
#[test]
fn parallel_grep_ignores_error_for_file_after_limit() {
    let root = fixture_root();
    write_fixture(&root, PARALLEL_FILE_COUNT);
    let index = scan(&root);
    replace_with_outside_symlink(&root, "file-0200.txt");
    let hits = index.grep(NEEDLE, 1).unwrap();
    assert_eq!(hits, index.grep_sequential(NEEDLE, 1).unwrap());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, Path::new("file-0000.txt"));
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(outside_path(&root)).unwrap();
}

fn hit(line: usize) -> SearchHit {
    SearchHit {
        path: "a.txt".into(),
        line,
        text: format!("line {line}"),
    }
}

fn other_error(message: &str) -> io::Error {
    io::Error::other(message.to_string())
}

#[test]
fn merge_of_no_chunks_is_empty() {
    assert_eq!(
        merge_results(Vec::new(), 3).unwrap(),
        Vec::<SearchHit>::new()
    );
    assert_eq!(
        merge_results(vec![Vec::new()], 3).unwrap(),
        Vec::<SearchHit>::new()
    );
}

#[test]
fn merge_concatenates_chunks_in_order() {
    let chunks = vec![vec![Ok(vec![hit(1)])], vec![Ok(vec![hit(2)])]];
    assert_eq!(merge_results(chunks, 10).unwrap(), [hit(1), hit(2)]);
}

#[test]
fn merge_truncates_to_limit_inside_a_file() {
    let chunks = vec![
        vec![Ok(vec![hit(1), hit(2), hit(3)])],
        vec![Ok(vec![hit(4)])],
    ];
    assert_eq!(merge_results(chunks, 2).unwrap(), [hit(1), hit(2)]);
}

#[test]
fn merge_returns_error_that_comes_before_the_limit() {
    let chunks = vec![vec![Ok(vec![hit(1)])], vec![Err(other_error("boom"))]];
    let error = merge_results(chunks, 5).unwrap_err();
    assert_eq!(error.to_string(), "boom");
}

#[test]
fn merge_ignores_error_after_limit_is_reached() {
    let chunks = vec![
        vec![Ok(vec![hit(1), hit(2)])],
        vec![Err(other_error("boom"))],
    ];
    assert_eq!(merge_results(chunks, 2).unwrap(), [hit(1), hit(2)]);
}

#[test]
fn merge_returns_first_error_in_index_order() {
    let chunks = vec![
        vec![Ok(vec![hit(1)])],
        vec![Err(other_error("first"))],
        vec![Err(other_error("second"))],
    ];
    assert_eq!(merge_results(chunks, 10).unwrap_err().to_string(), "first");
}
