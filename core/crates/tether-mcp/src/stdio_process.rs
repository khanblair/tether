//! Small process helpers for the MCP stdio transport.

use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncRead, AsyncReadExt};

const STDERR_TAIL_BYTES: usize = 8 * 1024;

pub(super) fn kill_process_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        let group = format!("-{pid}");
        drop(
            std::process::Command::new("kill")
                .args(["-KILL", &group])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status(),
        );
    }
    #[cfg(not(unix))]
    let _ = pid;
}

pub(super) fn line_text(mut bytes: Vec<u8>) -> Result<String, String> {
    while matches!(bytes.last(), Some(b'\n' | b'\r')) {
        bytes.pop();
    }
    String::from_utf8(bytes).map_err(|_| "stdio line is not UTF-8".to_owned())
}

#[expect(
    clippy::excessive_nesting,
    reason = "The stderr tail loop bounds retained output"
)]
pub(super) async fn read_stderr(
    mut reader: impl AsyncRead + Unpin,
    tail: Arc<Mutex<VecDeque<u8>>>,
) {
    let mut buffer = [0_u8; 4096];
    loop {
        let read = match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => return,
            Ok(read) => read,
        };
        if let Ok(mut output) = tail.lock() {
            output.extend(&buffer[..read]);
            while output.len() > STDERR_TAIL_BYTES {
                output.pop_front();
            }
        }
    }
}

pub(super) fn shell_quote(value: &str) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-:=".contains(&byte))
    {
        return value.to_owned();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}
