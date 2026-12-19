use std::io::Cursor;
use std::process::{Command, Stdio};
use std::sync::mpsc::TrySendError;
use std::time::{Duration, Instant};

use super::{
    RunOutcome, RunRequest, STREAM_CHANNEL_CAPACITY, StreamChunk, spawn_reader, stream_channel,
    stream_process,
};
use tether_sandbox::OutputSink;
use tokio_util::sync::CancellationToken;

const PRODUCER_ATTEMPTS: usize = STREAM_CHANNEL_CAPACITY * 4;

struct NoopSink;

impl OutputSink for NoopSink {
    fn stdout(&mut self, _bytes: &[u8]) {}

    fn stderr(&mut self, _bytes: &[u8]) {}
}

fn chunk() -> StreamChunk {
    StreamChunk {
        stderr: false,
        bytes: vec![b'x'],
    }
}

#[test]
fn stream_channel_stops_a_slow_consumer_from_growing_the_queue() {
    let (sender, receiver) = stream_channel();
    let mut accepted = 0;
    let mut full = 0;
    for _ in 0..PRODUCER_ATTEMPTS {
        match sender.try_send(chunk()) {
            Ok(()) => accepted += 1,
            Err(TrySendError::Full(_)) => full += 1,
            Err(TrySendError::Disconnected(_)) => panic!("stream receiver disconnected"),
        }
    }

    assert_eq!(accepted, STREAM_CHANNEL_CAPACITY);
    assert_eq!(full, PRODUCER_ATTEMPTS - STREAM_CHANNEL_CAPACITY);
    assert_eq!(receiver.try_iter().count(), STREAM_CHANNEL_CAPACITY);
}

#[test]
fn cancellation_releases_a_reader_blocked_on_a_full_queue() {
    let mut child = Command::new("sleep")
        .arg("60")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start sleep");
    let (sender, receiver) = stream_channel();
    for _ in 0..STREAM_CHANNEL_CAPACITY {
        sender.send(chunk()).expect("fill stream queue");
    }
    let reader = spawn_reader(Cursor::new(vec![b'x']), false, sender);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let started = Instant::now();
    let mut sink = NoopSink;

    let report = stream_process(
        &mut child,
        &receiver,
        &RunRequest::default(),
        &mut sink,
        &cancel,
    )
    .expect("cancelled run");
    drop(receiver);

    assert_eq!(report.outcome, RunOutcome::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(10));
    reader.join().expect("reader exits after receiver drop");
}

#[test]
fn closing_both_streams_is_seen_after_their_end_markers() {
    let mut child = Command::new("true")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start true");
    let stdout = child.stdout.take().expect("stdout pipe");
    let stderr = child.stderr.take().expect("stderr pipe");
    let (sender, receiver) = stream_channel();
    let stdout_reader = spawn_reader(stdout, false, sender.clone());
    let stderr_reader = spawn_reader(stderr, true, sender);
    let cancel = CancellationToken::new();
    let mut sink = NoopSink;

    let report = stream_process(
        &mut child,
        &receiver,
        &RunRequest::default(),
        &mut sink,
        &cancel,
    )
    .expect("closed run");

    assert_eq!(report.outcome, RunOutcome::Exited(0));
    stdout_reader.join().expect("stdout reader exits");
    stderr_reader.join().expect("stderr reader exits");
}
