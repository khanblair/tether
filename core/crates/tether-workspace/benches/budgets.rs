//! Host-side workspace index and grep budget measurements.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tether_workspace::{FileIndex, PathGuard};
use ulid::Ulid;

const FILE_COUNT: usize = 10_000;
const ITERATIONS: usize = 10;
const GREP_BUDGET_MS: f64 = 500.0;

struct WorkspaceFixture {
    path: PathBuf,
}

impl Drop for WorkspaceFixture {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.path));
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("workspace budgets: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let iterations = parse_iterations(std::env::args().skip(1))?;
    let fixture = create_fixture()?;
    let scan_samples = measure_scan(&fixture.path, iterations)?;
    let index = scan(&fixture.path)?;
    if index.files().len() != FILE_COUNT {
        return Err(format!("index has {} files", index.files().len()));
    }
    let grep_samples = measure_grep(&index, iterations)?;
    let passed = print_budget("file_index_10000_files", &scan_samples, GREP_BUDGET_MS)
        & print_budget("grep_10000_files", &grep_samples, GREP_BUDGET_MS);
    if !passed && has_assert_flag() {
        return Err("one or more workspace budgets failed".into());
    }
    Ok(())
}

fn create_fixture() -> Result<WorkspaceFixture, String> {
    let path = std::env::temp_dir().join(format!("tether-workspace-bench-{}", Ulid::generate()));
    fs::create_dir(&path).map_err(|error| format!("create fixture: {error}"))?;
    for number in 0..FILE_COUNT {
        let name = format!("file-{number:05}.txt");
        let text = if number + 1 == FILE_COUNT {
            "benchmark needle\n"
        } else {
            "ordinary file\n"
        };
        if let Err(error) = fs::write(path.join(name), text) {
            drop(fs::remove_dir_all(&path));
            return Err(format!("write fixture: {error}"));
        }
    }
    Ok(WorkspaceFixture { path })
}

fn scan(path: &Path) -> Result<FileIndex, String> {
    let guard = PathGuard::new(path).map_err(|error| format!("guard: {error}"))?;
    FileIndex::scan(guard).map_err(|error| format!("scan: {error}"))
}

fn measure_scan(path: &Path, iterations: usize) -> Result<Vec<f64>, String> {
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let index = scan(path)?;
        if index.files().len() != FILE_COUNT {
            return Err(format!("scan has {} files", index.files().len()));
        }
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn measure_grep(index: &FileIndex, iterations: usize) -> Result<Vec<f64>, String> {
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let hits = index
            .grep("benchmark needle", 10)
            .map_err(|error| format!("grep: {error}"))?;
        if hits.len() != 1 {
            return Err(format!("grep returned {} hits", hits.len()));
        }
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn print_budget(name: &str, samples: &[f64], budget_ms: f64) -> bool {
    let p50 = percentile(samples, 50, 100);
    let p95 = percentile(samples, 95, 100);
    let passed = p95 <= budget_ms;
    println!(
        "budget {name} p50={p50:.2}ms p95={p95:.2}ms budget={budget_ms:.0}ms {}",
        if passed { "PASS" } else { "FAIL" }
    );
    passed
}

fn percentile(samples: &[f64], numerator: usize, denominator: usize) -> f64 {
    let mut ordered = samples.to_vec();
    ordered.sort_unstable_by(f64::total_cmp);
    let index = ordered
        .len()
        .saturating_mul(numerator)
        .div_ceil(denominator)
        .saturating_sub(1);
    ordered[index]
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

fn parse_iterations<I>(args: I) -> Result<usize, String>
where
    I: Iterator<Item = String>,
{
    let mut iterations = ITERATIONS;
    for argument in args {
        if argument == "--assert" || argument == "--bench" {
            continue;
        }
        if let Some(value) = argument.strip_prefix("--iterations=") {
            iterations = value
                .parse()
                .map_err(|_| "--iterations must be a positive integer".to_owned())?;
        } else {
            return Err(format!("unknown argument {argument}"));
        }
    }
    if iterations == 0 {
        return Err("--iterations must be a positive integer".into());
    }
    Ok(iterations)
}

fn has_assert_flag() -> bool {
    std::env::args().any(|argument| argument == "--assert")
}
