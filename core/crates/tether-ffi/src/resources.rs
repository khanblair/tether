//! Process and bounded storage resource readouts.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WALK_BUDGET: Duration = Duration::from_millis(100);
const CLOCK_TICKS_PER_SECOND: u64 = 100;

/// App CPU, memory, and disk usage at one sample time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ResourceUsageView {
    /// Resident memory in bytes.
    pub rss_bytes: u64,
    /// Peak resident memory in bytes.
    pub peak_rss_bytes: u64,
    /// Cumulative user plus system CPU time in milliseconds.
    pub cpu_time_ms: u64,
    /// Number of process threads.
    pub thread_count: u64,
    /// Bytes below the app data root.
    pub data_bytes: u64,
    /// Bytes below the app cache root.
    pub cache_bytes: u64,
    /// Bytes in the sibling database and SQLite sidecars.
    pub database_bytes: u64,
    /// Unix timestamp of the sample in milliseconds.
    pub sampled_at_ms: i64,
    /// Whether the process readout came from `/proc`.
    pub proc_available: bool,
    /// Whether any bounded directory walk stopped at its time budget.
    pub truncated: bool,
}

/// Reads process counters and bounded directory sizes.
#[must_use]
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)]
pub fn app_resource_usage(data_root: String, cache_root: String) -> ResourceUsageView {
    let data_root = Path::new(&data_root);
    let cache_root = Path::new(&cache_root);
    let (data_bytes, data_truncated) = bounded_size(data_root);
    let (cache_bytes, cache_truncated) = bounded_size(cache_root);
    let database = data_root
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join("databases/tether.db");
    let (database_bytes, database_truncated) = database_size(&database);
    let process = process_usage();
    ResourceUsageView {
        rss_bytes: process.map_or(0, |value| value.rss_bytes),
        peak_rss_bytes: process.map_or(0, |value| value.peak_rss_bytes),
        cpu_time_ms: process.map_or(0, |value| value.cpu_time_ms),
        thread_count: process.map_or(0, |value| value.thread_count),
        data_bytes,
        cache_bytes,
        database_bytes,
        sampled_at_ms: now_ms(),
        proc_available: process.is_some(),
        truncated: data_truncated || cache_truncated || database_truncated,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessUsage {
    rss_bytes: u64,
    peak_rss_bytes: u64,
    cpu_time_ms: u64,
    thread_count: u64,
}

fn process_usage() -> Option<ProcessUsage> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    let (rss_bytes, peak_rss_bytes, thread_count) = parse_status(&status)?;
    let cpu_time_ms = parse_stat_cpu_ms(&stat, CLOCK_TICKS_PER_SECOND)?;
    Some(ProcessUsage {
        rss_bytes,
        peak_rss_bytes,
        cpu_time_ms,
        thread_count,
    })
}

fn parse_status(text: &str) -> Option<(u64, u64, u64)> {
    let rss = status_value(text, "VmRSS:")?;
    let peak = status_value(text, "VmPeak:")?;
    let threads = status_value(text, "Threads:")?;
    Some((rss.saturating_mul(1024), peak.saturating_mul(1024), threads))
}

fn status_value(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|value| value.split_whitespace().next())
        .and_then(|value| value.parse().ok())
}

fn parse_stat_cpu_ms(text: &str, ticks_per_second: u64) -> Option<u64> {
    let end = text.rfind(") ")?;
    let fields: Vec<_> = text.get(end + 2..)?.split_whitespace().collect();
    let user = fields.get(11)?.parse::<u64>().ok()?;
    let system = fields.get(12)?.parse::<u64>().ok()?;
    user.saturating_add(system)
        .checked_mul(1_000)?
        .checked_div(ticks_per_second)
}

fn database_size(path: &Path) -> (u64, bool) {
    let mut total: u64 = 0;
    let mut truncated = false;
    for suffix in ["", "-wal", "-shm"] {
        let (bytes, stopped) = bounded_file_size(Path::new(&format!("{}{suffix}", path.display())));
        total = total.saturating_add(bytes);
        truncated |= stopped;
    }
    (total, truncated)
}

fn bounded_size(path: &Path) -> (u64, bool) {
    let deadline = Instant::now() + WALK_BUDGET;
    bounded_size_until(path, deadline)
}

fn bounded_size_until(path: &Path, deadline: Instant) -> (u64, bool) {
    if Instant::now() >= deadline {
        return (0, true);
    }
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return (0, false);
    };
    if metadata.file_type().is_symlink() {
        return (0, false);
    }
    if metadata.is_file() {
        return (metadata.len(), false);
    }
    if !metadata.is_dir() {
        return (0, false);
    }
    let Ok(entries) = fs::read_dir(path) else {
        return (0, false);
    };
    let mut total: u64 = 0;
    for entry in entries {
        if Instant::now() >= deadline {
            return (total, true);
        }
        let Ok(entry) = entry else {
            continue;
        };
        let (bytes, truncated) = bounded_size_until(&entry.path(), deadline);
        total = total.saturating_add(bytes);
        if truncated {
            return (total, true);
        }
    }
    (total, false)
}

fn bounded_file_size(path: &Path) -> (u64, bool) {
    let deadline = Instant::now() + WALK_BUDGET;
    if Instant::now() >= deadline {
        return (0, true);
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => (0, false),
        Ok(metadata) if metadata.is_file() => (metadata.len(), false),
        _ => (0, false),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|value| i64::try_from(value.as_millis()).ok())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "resources_tests.rs"]
mod tests;
