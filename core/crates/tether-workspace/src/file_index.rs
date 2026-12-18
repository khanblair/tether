//! A workspace-relative file index and bounded text search.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::PathGuard;
use crate::ignore_rules::IgnoreRules;

/// Smallest index that `grep` searches on several threads. Smaller indexes
/// are searched on the calling thread, where thread start-up would cost more.
pub(crate) const PARALLEL_MIN_FILES: usize = 256;

/// Upper bound on the threads one `grep` call starts.
const MAX_GREP_THREADS: usize = 4;

/// One indexed regular file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedFile {
    /// Workspace-relative path.
    pub path: PathBuf,
    /// File size in bytes at the last scan.
    pub bytes: u64,
}

/// A matching text line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// Workspace-relative path.
    pub path: PathBuf,
    /// One-based line number.
    pub line: usize,
    /// Matching line without a trailing newline.
    pub text: String,
}

/// Snapshot of regular files under a guarded workspace.
#[derive(Debug, Clone)]
pub struct FileIndex {
    guard: PathGuard,
    files: Vec<IndexedFile>,
    rules: IgnoreRules,
}

impl FileIndex {
    /// Scans files with Git-compatible ignore files and Tether defaults.
    ///
    /// # Errors
    /// Returns an error when a directory or ignore file cannot be read.
    pub fn scan(guard: PathGuard) -> io::Result<Self> {
        let mut rules = IgnoreRules::load(guard.root())?;
        let walk = rules.walk(false)?;
        let mut files: Vec<IndexedFile> = walk
            .files
            .into_iter()
            .map(|file| IndexedFile {
                path: file.relative,
                bytes: file.bytes,
            })
            .collect();
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Self {
            guard,
            files,
            rules,
        })
    }

    /// Every indexed file in path order.
    #[must_use]
    pub fn files(&self) -> &[IndexedFile] {
        &self.files
    }

    /// Whether a relative path, or a folder above it, is ignored by the scan.
    #[must_use]
    pub fn is_ignored(&self, relative: &Path) -> bool {
        let is_dir = fs::symlink_metadata(self.guard.root().join(relative))
            .is_ok_and(|metadata| metadata.is_dir());
        self.rules.is_ignored(relative, is_dir)
    }

    /// Files whose relative path matches a simple `*` glob.
    #[must_use]
    pub fn glob(&self, pattern: &str) -> Vec<&IndexedFile> {
        self.files
            .iter()
            .filter(|file| glob_match(pattern, &file.path.to_string_lossy()))
            .collect()
    }

    /// Finds text in indexed files, stopping after `limit` matching lines.
    ///
    /// # Errors
    /// Returns an error if an indexed file changed to a disallowed path or cannot be read.
    pub fn grep(&self, needle: &str, limit: usize) -> io::Result<Vec<SearchHit>> {
        if needle.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        if self.files.len() < PARALLEL_MIN_FILES {
            return self.grep_sequential(needle, limit);
        }
        self.grep_parallel(needle, limit, grep_worker_count())
    }

    /// Searches files one after another in index order.
    pub(crate) fn grep_sequential(&self, needle: &str, limit: usize) -> io::Result<Vec<SearchHit>> {
        let mut hits = Vec::new();
        let mut files = self.files.iter();
        while let Some(file) = files.next().filter(|_| hits.len() < limit) {
            let path = self.guard.resolve(&file.path)?;
            grep_file(&path, &file.path, needle, limit, &mut hits)?;
        }
        Ok(hits)
    }

    /// Splits the index into contiguous chunks, searches each on its own
    /// thread, and merges the results in index order.
    fn grep_parallel(
        &self,
        needle: &str,
        limit: usize,
        worker_count: usize,
    ) -> io::Result<Vec<SearchHit>> {
        let chunk_size = self.files.len().div_ceil(worker_count);
        let chunk_results = std::thread::scope(|scope| {
            let handles: Vec<_> = self
                .files
                .chunks(chunk_size)
                .map(|chunk| scope.spawn(move || self.grep_chunk(chunk, needle, limit)))
                .collect();
            handles.into_iter().map(join_worker).collect::<Vec<_>>()
        });
        merge_results(chunk_results, limit)
    }

    /// Searches one chunk in order. Stops after the first error, and once the
    /// chunk alone has `limit` hits, because no later result can be needed.
    fn grep_chunk(
        &self,
        chunk: &[IndexedFile],
        needle: &str,
        limit: usize,
    ) -> Vec<io::Result<Vec<SearchHit>>> {
        let mut walk = ChunkWalk::new(limit);
        chunk
            .iter()
            .map_while(|file| walk.search(|| self.search_file(file, needle, limit)))
            .collect()
    }

    /// Resolves one indexed file through the guard and searches it into a fresh vec.
    fn search_file(
        &self,
        file: &IndexedFile,
        needle: &str,
        limit: usize,
    ) -> io::Result<Vec<SearchHit>> {
        let path = self.guard.resolve(&file.path)?;
        let mut file_hits = Vec::new();
        grep_file(&path, &file.path, needle, limit, &mut file_hits)?;
        Ok(file_hits)
    }
}

/// Waits for one worker. A panicked worker becomes a single error entry,
/// so the error is returned only if the merge reaches it.
fn join_worker(
    handle: std::thread::ScopedJoinHandle<'_, Vec<io::Result<Vec<SearchHit>>>>,
) -> Vec<io::Result<Vec<SearchHit>>> {
    handle
        .join()
        .unwrap_or_else(|_| vec![Err(io::Error::other("search worker panicked"))])
}

/// Tracks one worker's progress through its chunk.
struct ChunkWalk {
    limit: usize,
    hits: usize,
    done: bool,
}

impl ChunkWalk {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            hits: 0,
            done: false,
        }
    }

    /// Runs one file search and returns its result. Returns `None` once the
    /// chunk must stop: after an error, or once its hits reach `limit`.
    fn search(
        &mut self,
        search_one: impl FnOnce() -> io::Result<Vec<SearchHit>>,
    ) -> Option<io::Result<Vec<SearchHit>>> {
        if self.done {
            return None;
        }
        let result = search_one();
        self.done = match &result {
            Ok(file_hits) => {
                self.hits = self.hits.saturating_add(file_hits.len());
                self.hits >= self.limit
            }
            Err(_) => true,
        };
        Some(result)
    }
}

/// Number of worker threads for a parallel search: the available cores,
/// capped at `MAX_GREP_THREADS`.
fn grep_worker_count() -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(MAX_GREP_THREADS)
}

/// Joins per-chunk results in index order into the result a sequential search
/// would return. Stops at `limit` hits, and returns the first error reached
/// before that.
pub(crate) fn merge_results(
    chunks: Vec<Vec<io::Result<Vec<SearchHit>>>>,
    limit: usize,
) -> io::Result<Vec<SearchHit>> {
    let mut hits = Vec::new();
    for result in chunks.into_iter().flatten() {
        if hits.len() >= limit {
            break;
        }
        let file_hits = result?;
        hits.extend(file_hits.into_iter().take(limit - hits.len()));
    }
    Ok(hits)
}

/// Appends matching lines from one file until `hits` reaches `limit`.
fn grep_file(
    path: &Path,
    relative: &Path,
    needle: &str,
    limit: usize,
    hits: &mut Vec<SearchHit>,
) -> io::Result<()> {
    let reader = BufReader::new(File::open(path)?);
    let mut file_hits = Vec::new();
    for (number, line) in reader.lines().enumerate() {
        let text = match line {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => return Ok(()),
            Err(error) => return Err(error),
        };
        if text.contains(needle) && hits.len() + file_hits.len() < limit {
            file_hits.push(SearchHit {
                path: relative.to_path_buf(),
                line: number + 1,
                text,
            });
        }
    }
    hits.extend(file_hits);
    Ok(())
}

fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern = pattern.as_bytes();
    let value = value.as_bytes();
    let mut pattern_index = 0;
    let mut value_index = 0;
    let mut star = None;
    let mut star_value = 0;
    while value_index < value.len() {
        if pattern_index < pattern.len() && pattern[pattern_index] == value[value_index] {
            pattern_index += 1;
            value_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
            star = Some(pattern_index);
            star_value = value_index;
            pattern_index += 1;
        } else if let Some(star_index) = star {
            pattern_index = star_index + 1;
            star_value += 1;
            value_index = star_value;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == b'*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn wildcard_matching_backtracks_after_a_star() {
        assert!(glob_match("a*b", "abab"));
        assert!(glob_match("*b", "abab"));
        assert!(glob_match("a*b*c", "aXbYbc"));
    }

    #[test]
    fn wildcard_matches_empty_value() {
        assert!(glob_match("*", ""));
    }

    #[test]
    fn pattern_without_a_star_keeps_exact_matching() {
        assert!(glob_match("src/main.rs", "src/main.rs"));
        assert!(!glob_match("src/main.rs", "src/lib.rs"));
    }
}
