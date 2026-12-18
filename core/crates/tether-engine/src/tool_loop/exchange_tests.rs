use super::helpers::finished_metadata;
use std::time::Duration;

#[test]
fn finished_run_call_carries_exit_code_and_duration() {
    let output = "executor: linux\nreason: selected\nexit code 23\nduration: 4 ms\n";

    assert_eq!(
        finished_metadata("run", output, false, Duration::from_millis(12)),
        (Some(23), 12)
    );
}

#[test]
fn finished_read_call_carries_duration_without_exit_code() {
    assert_eq!(
        finished_metadata("read_file", "contents", false, Duration::from_millis(7)),
        (None, 7)
    );
}
