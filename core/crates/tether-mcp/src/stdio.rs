//! MCP stdio server configuration and process seams.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tether_secrets::Secret;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::task::JoinHandle;

pub(crate) const MAX_LINE_BYTES: usize = 1024 * 1024;

#[path = "stdio_process.rs"]
mod stdio_process;
use stdio_process::{kill_process_group, line_text, read_stderr, shell_quote};

/// A local MCP server command and its environment.
pub struct StdioServerConfig {
    /// The local display name for the server.
    pub name: String,
    /// The executable to run.
    pub command: String,
    /// Arguments passed to the executable.
    pub args: Vec<String>,
    /// Environment values passed to the executable.
    pub env: Vec<(String, Secret)>,
    /// Optional guest working directory.
    ///
    /// The launcher must honor this path inside its guest environment.
    pub cwd: Option<PathBuf>,
}

impl fmt::Debug for StdioServerConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StdioServerConfig")
            .field("name", &self.name)
            .field("command", &self.command)
            .field("args", &self.args)
            .field(
                "env",
                &self
                    .env
                    .iter()
                    .map(|(name, _)| (name, "<secret>"))
                    .collect::<Vec<_>>(),
            )
            .field("cwd", &self.cwd)
            .finish()
    }
}

impl StdioServerConfig {
    /// Returns the command shown on an approval card with values masked.
    #[must_use]
    pub fn display_command(&self) -> String {
        let mut parts = self
            .env
            .iter()
            .map(|(name, _)| format!("{name}=<secret>"))
            .collect::<Vec<_>>();
        parts.push(shell_quote(&self.command));
        parts.extend(self.args.iter().map(|arg| shell_quote(arg)));
        parts.join(" ")
    }

    pub(crate) fn launch_spec(&self) -> Result<StdioLaunchSpec, String> {
        let env = self
            .env
            .iter()
            .map(|(name, value)| {
                value
                    .expose_text()
                    .map(|value| (name.clone(), value.to_owned()))
                    .map_err(|_| "invalid environment secret".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(StdioLaunchSpec {
            command: self.command.clone(),
            args: self.args.clone(),
            env,
            cwd: self.cwd.clone(),
        })
    }
}
/// The server kind used by an MCP session.
pub enum McpServer {
    /// A Streamable HTTP server.
    Http(crate::McpServerConfig),
    /// A server speaking newline-delimited JSON-RPC over stdio.
    Stdio(StdioServerConfig),
}

/// A resolved command passed to a stdio launcher.
pub struct StdioLaunchSpec {
    /// The executable to run.
    pub command: String,
    /// Arguments passed to the executable.
    pub args: Vec<String>,
    /// Environment values passed to the executable.
    pub env: Vec<(String, String)>,
    /// Optional working directory.
    pub cwd: Option<PathBuf>,
}

impl fmt::Debug for StdioLaunchSpec {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StdioLaunchSpec")
            .field("command", &self.command)
            .field("args", &self.args)
            .field(
                "env",
                &self
                    .env
                    .iter()
                    .map(|(name, _)| (name, "<secret>"))
                    .collect::<Vec<_>>(),
            )
            .field("cwd", &self.cwd)
            .finish()
    }
}

/// A child process launched for one MCP stdio session.
pub trait StdioChild: Send + Sync {
    /// Writes bytes to the child's stdin.
    fn write_stdin(&mut self, bytes: &[u8]) -> StdioFuture<'_, ()>;
    /// Reads one newline-delimited stdout message.
    fn read_stdout_line(&mut self) -> StdioFuture<'_, Option<String>>;
    /// Returns the bounded stderr tail collected so far.
    fn stderr_tail(&self) -> String;
    /// Closes stdin.
    fn close_stdin(&mut self) -> StdioFuture<'_, ()>;
    /// Waits for process exit.
    fn wait(&mut self) -> StdioFuture<'_, ()>;
    /// Kills the process.
    fn kill(&mut self) -> StdioFuture<'_, ()>;
    /// Waits for the stderr drain task, when the child has one.
    fn wait_stderr(&mut self) -> StdioFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    /// Marks the partial stdout line for discard before the next response.
    fn discard_partial_line(&mut self) {}
}

/// A launcher for MCP stdio server processes.
pub trait StdioLauncher: Send + Sync {
    /// Starts a server with the exact command and environment supplied.
    fn launch(&self, spec: StdioLaunchSpec) -> StdioLaunchFuture;
}

/// A future returned by a stdio child operation.
pub type StdioFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// A future returned by a stdio launcher.
pub type StdioLaunchFuture =
    Pin<Box<dyn Future<Output = Result<Box<dyn StdioChild>, String>> + Send>>;

/// The production launcher for commands available to the host process.
#[derive(Debug, Clone, Copy, Default)]
pub struct TokioStdioLauncher;

impl StdioLauncher for TokioStdioLauncher {
    fn launch(&self, spec: StdioLaunchSpec) -> StdioLaunchFuture {
        Box::pin(async move { TokioStdioChild::spawn(spec) })
    }
}

struct TokioStdioChild {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    /// Bytes of a line read so far. A dropped read (timeout or cancel) keeps them,
    /// so the next read does not start in the middle of a line.
    partial: Vec<u8>,
    /// Whether the partial line is stale after a request timeout.
    discard_partial: bool,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    stderr_drain: Option<JoinHandle<()>>,
}

impl TokioStdioChild {
    fn spawn(spec: StdioLaunchSpec) -> Result<Box<dyn StdioChild>, String> {
        let mut command = tokio::process::Command::new(spec.command);
        command.args(spec.args).env_clear().envs(spec.env);
        if let Some(cwd) = spec.cwd {
            command.current_dir(cwd);
        }
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| error.to_string())?;
        let stdin = child.stdin.take().ok_or("missing stdio stdin".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or("missing stdio stdout".to_owned())?;
        let stderr = child
            .stderr
            .take()
            .ok_or("missing stdio stderr".to_owned())?;
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        let stderr_drain = tokio::spawn(read_stderr(stderr, Arc::clone(&tail)));
        Ok(Box::new(Self {
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            partial: Vec::new(),
            discard_partial: false,
            stderr: tail,
            stderr_drain: Some(stderr_drain),
        }))
    }
}

impl StdioChild for TokioStdioChild {
    fn write_stdin(&mut self, bytes: &[u8]) -> StdioFuture<'_, ()> {
        let bytes = bytes.to_owned();
        Box::pin(async move {
            self.stdin
                .as_mut()
                .ok_or("stdio stdin is closed".to_owned())?
                .write_all(&bytes)
                .await
                .map_err(|error| error.to_string())
        })
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded reader handles one line in a single loop"
    )]
    fn read_stdout_line(&mut self) -> StdioFuture<'_, Option<String>> {
        Box::pin(async move {
            if self.discard_partial {
                self.partial.clear();
                self.discard_stale_line().await?;
                self.discard_partial = false;
            }
            loop {
                let chunk = self
                    .stdout
                    .fill_buf()
                    .await
                    .map_err(|error| error.to_string())?;
                if chunk.is_empty() {
                    let bytes = std::mem::take(&mut self.partial);
                    return if bytes.is_empty() {
                        Ok(None)
                    } else {
                        line_text(bytes).map(Some)
                    };
                }
                let count = chunk
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(chunk.len(), |index| index + 1);
                if self.partial.len() + count > MAX_LINE_BYTES {
                    self.partial.clear();
                    return Err("stdio line exceeds the one MiB limit".to_owned());
                }
                let terminated = chunk[count - 1] == b'\n';
                self.partial.extend_from_slice(&chunk[..count]);
                self.stdout.consume(count);
                if terminated {
                    break;
                }
            }
            line_text(std::mem::take(&mut self.partial)).map(Some)
        })
    }

    fn stderr_tail(&self) -> String {
        self.stderr
            .lock()
            .map(|mut tail| String::from_utf8_lossy(tail.make_contiguous()).into_owned())
            .unwrap_or_default()
    }

    fn close_stdin(&mut self) -> StdioFuture<'_, ()> {
        Box::pin(async move {
            drop(self.stdin.take());
            Ok(())
        })
    }

    fn wait(&mut self) -> StdioFuture<'_, ()> {
        Box::pin(async move {
            self.child
                .wait()
                .await
                .map(|_| ())
                .map_err(|error| error.to_string())
        })
    }

    fn kill(&mut self) -> StdioFuture<'_, ()> {
        Box::pin(async move {
            let pid = self.child.id();
            let result = self.child.kill().await;
            kill_process_group(pid);
            result.map_err(|error| error.to_string())
        })
    }

    #[expect(
        clippy::excessive_nesting,
        reason = "The stderr join handle has one optional lifecycle state."
    )]
    fn wait_stderr(&mut self) -> StdioFuture<'_, ()> {
        Box::pin(async move {
            if let Some(handle) = self.stderr_drain.take() {
                handle.await.map_err(|error| error.to_string())?;
            }
            Ok(())
        })
    }

    fn discard_partial_line(&mut self) {
        self.discard_partial = true;
    }
}

impl Drop for TokioStdioChild {
    fn drop(&mut self) {
        kill_process_group(self.child.id());
    }
}

impl TokioStdioChild {
    #[expect(
        clippy::excessive_nesting,
        reason = "The bounded stale-line reader has one EOF and one newline branch."
    )]
    async fn discard_stale_line(&mut self) -> Result<(), String> {
        loop {
            let chunk = self
                .stdout
                .fill_buf()
                .await
                .map_err(|error| error.to_string())?;
            if chunk.is_empty() {
                return Ok(());
            }
            let count = chunk
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(chunk.len(), |index| index + 1);
            let terminated = chunk[count - 1] == b'\n';
            self.stdout.consume(count);
            if terminated {
                return Ok(());
            }
        }
    }
}
