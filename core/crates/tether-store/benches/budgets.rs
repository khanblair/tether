//! Host-side storage budget measurements.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rusqlite::{Connection, params};
use tempfile::{TempDir, tempdir};
use tether_store::Store;
use tether_types::SessionId;

const ITERATIONS: usize = 20;
const DATABASE_BUDGET_MS: f64 = 20.0;
const SEARCH_BUDGET_MS: f64 = 20.0;

struct Fixture {
    _directory: TempDir,
    database: PathBuf,
    session: SessionId,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("storage budgets: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let iterations = parse_iterations(std::env::args().skip(1))?;
    let database_fixture = transcript_fixture(500)?;
    let open_samples = measure_open_and_first_query(&database_fixture, iterations)?;
    let transcript_samples = measure_transcript_load(&database_fixture, iterations)?;
    let search_fixture = transcript_fixture(10_000)?;
    let search_samples = measure_search(&search_fixture, iterations)?;

    let mut passed = true;
    passed &= print_budget("store_open_first_query", &open_samples, DATABASE_BUDGET_MS);
    passed &= print_budget("transcript_load", &transcript_samples, DATABASE_BUDGET_MS);
    passed &= print_budget(
        "fts_search_10000_messages",
        &search_samples,
        SEARCH_BUDGET_MS,
    );
    if !passed && has_assert_flag() {
        return Err("one or more storage budgets failed".into());
    }
    Ok(())
}

fn transcript_fixture(message_count: usize) -> Result<Fixture, String> {
    let directory = tempdir().map_err(|error| format!("create fixture: {error}"))?;
    let database = directory.path().join("tether.db");
    drop(Store::open(&database).map_err(|error| format!("open fixture: {error}"))?);
    let mut connection =
        Connection::open(&database).map_err(|error| format!("open fixture rows: {error}"))?;
    connection
        .execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'bench', 'bench', 1)",
            [],
        )
        .map_err(|error| format!("insert project: {error}"))?;
    connection
        .execute(
            "INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'bench-model', 'ask', 'idle', 1, 1)",
            [],
        )
        .map_err(|error| format!("insert session: {error}"))?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("start fixture transaction: {error}"))?;
    for number in 0..message_count {
        let message_id = format!("message-{number:05}");
        let part_id = format!("part-{number:05}");
        let body = format!(r#"{{"kind":"text","text":"message {number} benchmark needle"}}"#);
        let sequence =
            i64::try_from(number).map_err(|error| format!("message sequence: {error}"))?;
        transaction
            .execute(
                "INSERT INTO messages (id, session_id, role, seq, created_at)
                 VALUES (?1, 's', 'user', ?2, ?2)",
                params![message_id, sequence],
            )
            .map_err(|error| format!("insert message: {error}"))?;
        transaction
            .execute(
                "INSERT INTO message_parts (id, message_id, seq, kind, body_json)
                 VALUES (?1, ?2, 0, 'text', ?3)",
                params![part_id, message_id, body],
            )
            .map_err(|error| format!("insert part: {error}"))?;
    }
    transaction
        .commit()
        .map_err(|error| format!("commit fixture: {error}"))?;
    Ok(Fixture {
        _directory: directory,
        database,
        session: SessionId::new("s"),
    })
}

fn measure_open_and_first_query(fixture: &Fixture, iterations: usize) -> Result<Vec<f64>, String> {
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let store = Store::open(&fixture.database).map_err(|error| format!("open: {error}"))?;
        store
            .session_usage(&fixture.session)
            .map_err(|error| format!("first query: {error}"))?;
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn measure_transcript_load(fixture: &Fixture, iterations: usize) -> Result<Vec<f64>, String> {
    let store = Store::open(&fixture.database).map_err(|error| format!("open: {error}"))?;
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let messages = store
            .messages(&fixture.session)
            .map_err(|error| format!("transcript: {error}"))?;
        if messages.len() != 500 {
            return Err(format!(
                "transcript fixture has {} messages",
                messages.len()
            ));
        }
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn measure_search(fixture: &Fixture, iterations: usize) -> Result<Vec<f64>, String> {
    let store = Store::open(&fixture.database).map_err(|error| format!("open: {error}"))?;
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let hits = store
            .session_search("benchmark needle", 100)
            .map_err(|error| format!("search: {error}"))?;
        if hits.len() != 100 {
            return Err(format!("search returned {} hits", hits.len()));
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
