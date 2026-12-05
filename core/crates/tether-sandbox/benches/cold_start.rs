//! Host-side sandbox startup and epoch-interruption benchmark.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tempfile::tempdir;
use tokio_util::sync::CancellationToken;

use tether_sandbox::{
    ModuleCache, OutputSink, RunLimits, RunOutcome, RunSpec, SandboxRunner, WasiContextSpec,
};

const TRIVIAL_WAT: &str = "(module (func (export \"_start\")))";
const ENDLESS_WAT: &str = "(module (func (export \"_start\") (loop br 0)))";
const COLD_BUDGET_MS: f64 = 100.0;
const CACHED_BUDGET_MS: f64 = 20.0;

#[derive(Default)]
struct NoopSink;

impl OutputSink for NoopSink {
    fn stdout(&mut self, _bytes: &[u8]) {}

    fn stderr(&mut self, _bytes: &[u8]) {}
}

fn main() {
    if let Err(error) = run() {
        eprintln!("cold_start: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let (iterations, assert_limits) = parse_args(std::env::args().skip(1))?;
    let cold = measure_cold(iterations)?;
    let cached = measure_cached(iterations)?;
    let kill = measure_kill(iterations)?;
    let cold_passed = print_budget("sandbox_cold_start", &cold, COLD_BUDGET_MS);
    let cached_passed = print_budget("sandbox_cached_start", &cached, CACHED_BUDGET_MS);
    print_stats("kill_latency", &kill);
    println!(
        "{}",
        json!({
            "iterations": iterations,
            "cold_start": stats_json(&cold),
            "cached_start": stats_json(&cached),
            "kill_latency": stats_json(&kill),
        })
    );
    if assert_limits && (!cold_passed || !cached_passed) {
        return Err("one or more sandbox budgets failed".into());
    }
    Ok(())
}

fn parse_args<I>(mut args: I) -> Result<(usize, bool), String>
where
    I: Iterator<Item = String>,
{
    let mut iterations = 50;
    let mut assert_limits = false;
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--assert" => assert_limits = true,
            "--bench" => {}
            "--iterations" => {
                iterations = parse_iterations(args.next())?;
            }
            value if value.starts_with("--iterations=") => {
                iterations =
                    parse_iterations(value.split_once('=').map(|(_, value)| value.into()))?;
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok((iterations, assert_limits))
}

fn measure_cold(iterations: usize) -> Result<Vec<f64>, String> {
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let cache = Arc::new(ModuleCache::new().map_err(|error| format!("cache: {error:?}"))?);
        let bytes = wat::parse_str(TRIVIAL_WAT).map_err(|error| format!("wat: {error}"))?;
        let module = cache
            .load(&bytes)
            .map_err(|error| format!("module: {error:?}"))?;
        run_module(cache, module, RunLimits::default())?;
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn measure_cached(iterations: usize) -> Result<Vec<f64>, String> {
    let cache = Arc::new(ModuleCache::new().map_err(|error| format!("cache: {error:?}"))?);
    let bytes = wat::parse_str(TRIVIAL_WAT).map_err(|error| format!("wat: {error}"))?;
    cache
        .load(&bytes)
        .map_err(|error| format!("module: {error:?}"))?;
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let module = cache
            .load(&bytes)
            .map_err(|error| format!("cached module: {error:?}"))?;
        run_module(Arc::clone(&cache), module, RunLimits::default())?;
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn measure_kill(iterations: usize) -> Result<Vec<f64>, String> {
    let cache = Arc::new(ModuleCache::new().map_err(|error| format!("cache: {error:?}"))?);
    let bytes = wat::parse_str(ENDLESS_WAT).map_err(|error| format!("wat: {error}"))?;
    let module = cache
        .load(&bytes)
        .map_err(|error| format!("module: {error:?}"))?;
    let limits = RunLimits {
        timeout: Duration::from_millis(20),
        ..RunLimits::default()
    };
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let report = run_module_report(Arc::clone(&cache), Arc::clone(&module), limits)?;
        if report.outcome != RunOutcome::TimedOut {
            return Err(format!("infinite loop returned {:?}", report.outcome));
        }
        samples.push(milliseconds(started.elapsed()));
    }
    Ok(samples)
}

fn run_module(
    cache: Arc<ModuleCache>,
    module: Arc<wasmtime::Module>,
    limits: RunLimits,
) -> Result<(), String> {
    let report = run_module_report(cache, module, limits)?;
    if report.outcome != RunOutcome::Exited(0) {
        return Err(format!("trivial module returned {:?}", report.outcome));
    }
    Ok(())
}

fn run_module_report(
    cache: Arc<ModuleCache>,
    module: Arc<wasmtime::Module>,
    limits: RunLimits,
) -> Result<tether_sandbox::RunReport, String> {
    let workspace = tempdir().map_err(|error| format!("workspace: {error}"))?;
    let context =
        WasiContextSpec::new(workspace.path()).map_err(|error| format!("context: {error:?}"))?;
    let spec = RunSpec {
        module,
        argv: vec!["bench".into()],
        workspace: context,
        cwd: "/workspace".into(),
        pack_root: workspace.path().to_path_buf(),
        extra_mounts: Vec::new(),
        extra_env: BTreeMap::new(),
        limits,
    };
    let mut sink = NoopSink;
    let report = SandboxRunner::new(cache)
        .run(&spec, &mut sink, &CancellationToken::new())
        .map_err(|error| format!("run: {error:?}"))?;
    Ok(report)
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

fn parse_iterations(value: Option<String>) -> Result<usize, String> {
    let value = value.ok_or_else(|| "--iterations needs a value".to_owned())?;
    let iterations = value
        .parse()
        .map_err(|_| "--iterations must be a positive integer".to_owned())?;
    if iterations == 0 {
        return Err("--iterations must be a positive integer".into());
    }
    Ok(iterations)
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

fn print_stats(name: &str, samples: &[f64]) {
    println!(
        "bench {name} p50={:.2}ms p95={:.2}ms max={:.2}ms",
        percentile(samples, 50, 100),
        percentile(samples, 95, 100),
        samples.iter().copied().fold(0.0, f64::max)
    );
}

fn stats_json(samples: &[f64]) -> serde_json::Value {
    json!({
        "p50_ms": percentile(samples, 50, 100),
        "p95_ms": percentile(samples, 95, 100),
        "max_ms": samples.iter().copied().fold(0.0, f64::max),
    })
}
