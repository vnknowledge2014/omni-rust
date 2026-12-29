//! Omni-Rust Ring 1: capability traits (`Clock`, `Fs`, `Process`, `Rng`) and OS adapters.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::path::{Path, PathBuf};

use thiserror::Error;

pub mod os;

pub use os::{OsClock, OsFs, OsProcessRunner};

/// Errors produced by Ring 1 capability port operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PortError {
    /// Filesystem or stream I/O failure.
    #[error("I/O error{}: {message}", path.as_deref().map(|p| format!(" ({p})")).unwrap_or_default())]
    Io {
        /// Optional filesystem path associated with the error.
        path: Option<String>,
        /// Error detail message.
        message: String,
    },
    /// Invalid process specification (e.g., empty argv).
    #[error("invalid command specification: {reason}")]
    InvalidCommand {
        /// Explanation of the invalid specification.
        reason: String,
    },
    /// Failed to spawn the requested executable.
    #[error("failed to spawn '{program}': {message}")]
    Spawn {
        /// Program name or path.
        program: String,
        /// OS error detail.
        message: String,
    },
    /// Process exceeded its configured timeout and could not be cleanly finalized.
    #[error("command '{program}' timed out after {timeout_ms} ms")]
    Timeout {
        /// Program name or path.
        program: String,
        /// Timeout threshold in milliseconds.
        timeout_ms: u64,
    },
}

/// Structured command execution request passed to [`ProcessPort::run`].
///
/// Always executed directly via `argv` with strictly no shell interpolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Executable path followed by literal arguments (`argv[0]` is the program).
    pub argv: Vec<String>,
    /// Optional working directory for the child process.
    pub cwd: Option<PathBuf>,
    /// When `true`, clears inherited environment variables before applying `env_allowlist`.
    pub env_clear: bool,
    /// Inherited environment variable names preserved when `env_clear` is `true`.
    pub env_allowlist: Vec<String>,
    /// Explicit environment variable overrides applied after clearing/allowlisting.
    pub env_set: Vec<(String, String)>,
    /// Hard wall-clock execution timeout in milliseconds.
    pub timeout_ms: u64,
    /// Maximum bytes retained independently for `stdout` and `stderr`.
    pub max_output_bytes: usize,
    /// Optional bytes written to child `stdin` before closing the pipe.
    pub stdin: Option<Vec<u8>>,
}

impl CommandSpec {
    /// Constructs a [`CommandSpec`] with safe defaults (30s timeout, 16 MiB cap per stream).
    #[must_use]
    pub fn new(
        program: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut argv = Vec::new();
        argv.push(program.into());
        for arg in args {
            argv.push(arg.into());
        }
        Self {
            argv,
            cwd: None,
            env_clear: false,
            env_allowlist: Vec::new(),
            env_set: Vec::new(),
            timeout_ms: 30_000,
            max_output_bytes: 16 * 1024 * 1024,
            stdin: None,
        }
    }
}

/// Captured result of running a subprocess via [`ProcessPort::run`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    /// Exit status code if the process exited normally.
    pub exit_code: Option<i32>,
    /// Captured standard output (capped at `max_output_bytes`).
    pub stdout: Vec<u8>,
    /// Captured standard error (capped at `max_output_bytes`).
    pub stderr: Vec<u8>,
    /// `true` if `stdout` exceeded `max_output_bytes` and was truncated.
    pub stdout_truncated: bool,
    /// `true` if `stderr` exceeded `max_output_bytes` and was truncated.
    pub stderr_truncated: bool,
    /// `true` if the process exceeded `timeout_ms` and was killed.
    pub timed_out: bool,
    /// Elapsed wall-clock duration in milliseconds.
    pub duration_ms: u64,
}

impl CommandOutput {
    /// Returns `true` when the command exited with code `0` and did not time out.
    #[must_use]
    pub const fn success(&self) -> bool {
        !self.timed_out && matches!(self.exit_code, Some(0))
    }

    /// Decodes captured `stdout` lossily as UTF-8.
    #[must_use]
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// Decodes captured `stderr` lossily as UTF-8.
    #[must_use]
    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

/// Capability port for wall-clock and monotonic time queries.
pub trait ClockPort: Send + Sync {
    /// Current Unix timestamp in milliseconds.
    fn now_unix_ms(&self) -> u64;
    /// Current UTC timestamp formatted as RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
    fn now_rfc3339(&self) -> String;
    /// Monotonic elapsed nanoseconds from an adapter-defined epoch.
    fn monotonic_ns(&self) -> u64;
}

/// Capability port for filesystem reads and writes.
pub trait FsPort: Send + Sync {
    /// Reads a UTF-8 file completely into a `String`.
    fn read_to_string(&self, path: &Path) -> Result<String, PortError>;
    /// Reads raw bytes from a file.
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PortError>;
    /// Writes raw bytes to a file (creating or truncating it).
    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<(), PortError>;
    /// Returns `true` if a file or directory exists at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// Recursively creates directories along `path`.
    fn create_dir_all(&self, path: &Path) -> Result<(), PortError>;
    /// Removes a regular file at `path`.
    fn remove_file(&self, path: &Path) -> Result<(), PortError>;
    /// Lists immediate entry paths inside directory `path` in sorted order.
    fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>, PortError>;
}

/// Capability port for direct (non-shell) subprocess execution.
pub trait ProcessPort: Send + Sync {
    /// Executes `spec` directly without invoking a shell, enforcing timeout and output caps.
    ///
    /// If the process hits `spec.timeout_ms`, it is killed and `Ok(CommandOutput)` is returned
    /// with `timed_out = true` and any partial output captured up to the kill.
    fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, PortError>;
}

/// Capability port for deterministic or OS-backed random number generation.
pub trait RngPort: Send {
    /// Generates the next 64-bit pseudorandom integer.
    fn next_u64(&mut self) -> u64;
    /// Fills `dest` with pseudorandom bytes.
    fn fill_bytes(&mut self, dest: &mut [u8]);
}
