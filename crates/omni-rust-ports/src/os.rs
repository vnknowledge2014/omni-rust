//! Production OS adapters implementing the Ring 1 capability ports.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{ClockPort, CommandOutput, CommandSpec, FsPort, PortError, ProcessPort};

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Production clock adapter backed by [`SystemTime`] and a monotonic [`Instant`] epoch.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsClock;

impl OsClock {
    /// Creates a new [`OsClock`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ClockPort for OsClock {
    fn now_unix_ms(&self) -> u64 {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        u64::try_from(dur.as_millis()).unwrap_or(u64::MAX)
    }

    fn now_rfc3339(&self) -> String {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        format_unix_secs_rfc3339(secs)
    }

    fn monotonic_ns(&self) -> u64 {
        let start = MONOTONIC_EPOCH.get_or_init(Instant::now);
        u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

/// Formats UTC Unix epoch seconds into RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
#[must_use]
pub fn format_unix_secs_rfc3339(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Converts days since `1970-01-01` into proleptic Gregorian `(year, month, day)`.
///
/// Uses Howard Hinnant's `civil_from_days` algorithm.
const fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Production filesystem adapter backed by `std::fs`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsFs;

impl OsFs {
    /// Creates a new [`OsFs`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl FsPort for OsFs {
    fn read_to_string(&self, path: &Path) -> Result<String, PortError> {
        fs::read_to_string(path).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PortError> {
        fs::read(path).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })
    }

    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<(), PortError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|err| PortError::Io {
                path: Some(parent.display().to_string()),
                message: err.to_string(),
            })?;
        }
        fs::write(path, bytes).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn create_dir_all(&self, path: &Path) -> Result<(), PortError> {
        fs::create_dir_all(path).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })
    }

    fn remove_file(&self, path: &Path) -> Result<(), PortError> {
        fs::remove_file(path).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<PathBuf>, PortError> {
        let mut entries = Vec::new();
        let iter = fs::read_dir(path).map_err(|err| PortError::Io {
            path: Some(path.display().to_string()),
            message: err.to_string(),
        })?;
        for entry in iter {
            let entry = entry.map_err(|err| PortError::Io {
                path: Some(path.display().to_string()),
                message: err.to_string(),
            })?;
            entries.push(entry.path());
        }
        entries.sort();
        Ok(entries)
    }
}

/// Production subprocess runner using direct `argv` execution (no shell).
///
/// Enforces wall-clock timeouts via a `try_wait` polling loop + `kill`, and
/// caps retained `stdout`/`stderr` bytes while draining excess bytes so child
/// processes cannot deadlock on full pipes.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsProcessRunner;

impl OsProcessRunner {
    /// Creates a new [`OsProcessRunner`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

fn read_capped<R: Read>(mut reader: R, max_bytes: usize) -> (Vec<u8>, bool) {
    let mut captured = Vec::new();
    let mut truncated = false;
    let mut buf = [0u8; 8192];

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let remaining = max_bytes.saturating_sub(captured.len());
                if remaining >= n {
                    captured.extend_from_slice(&buf[..n]);
                } else {
                    if remaining > 0 {
                        captured.extend_from_slice(&buf[..remaining]);
                    }
                    truncated = true;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }

    (captured, truncated)
}

impl ProcessPort for OsProcessRunner {
    fn run(&self, spec: &CommandSpec) -> Result<CommandOutput, PortError> {
        let Some((program, args)) = spec.argv.split_first() else {
            return Err(PortError::InvalidCommand {
                reason: "argv must not be empty".to_owned(),
            });
        };
        if program.is_empty() {
            return Err(PortError::InvalidCommand {
                reason: "argv[0] program must not be empty".to_owned(),
            });
        }

        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if spec.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });

        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }

        if spec.env_clear {
            cmd.env_clear();
            for key in &spec.env_allowlist {
                if let Some(val) = std::env::var_os(key) {
                    cmd.env(key, val);
                }
            }
        }

        for (key, val) in &spec.env_set {
            cmd.env(key, val);
        }

        let start = Instant::now();
        let mut child = cmd.spawn().map_err(|err| PortError::Spawn {
            program: program.clone(),
            message: err.to_string(),
        })?;

        let stdin_handle = if let (Some(bytes), Some(mut child_stdin)) =
            (spec.stdin.clone(), child.stdin.take())
        {
            Some(thread::spawn(move || {
                let _ = child_stdin.write_all(&bytes);
                let _ = child_stdin.flush();
            }))
        } else {
            None
        };

        let max_output = spec.max_output_bytes;
        let stdout_handle = child
            .stdout
            .take()
            .map(|stdout| thread::spawn(move || read_capped(stdout, max_output)));
        let stderr_handle = child
            .stderr
            .take()
            .map(|stderr| thread::spawn(move || read_capped(stderr, max_output)));

        let timeout = Duration::from_millis(spec.timeout_ms);
        let mut poll_interval = Duration::from_millis(2);
        let mut timed_out = false;

        let exit_code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) => {
                    if start.elapsed() >= timeout {
                        timed_out = true;
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    thread::sleep(poll_interval);
                    if poll_interval < Duration::from_millis(10) {
                        poll_interval = (poll_interval * 2).min(Duration::from_millis(10));
                    }
                }
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(PortError::Io {
                        path: Some(program.clone()),
                        message: err.to_string(),
                    });
                }
            }
        };

        if let Some(handle) = stdin_handle {
            let _ = handle.join();
        }
        let (stdout, stdout_truncated) = match stdout_handle {
            Some(handle) => handle.join().unwrap_or_default(),
            None => (Vec::new(), false),
        };
        let (stderr, stderr_truncated) = match stderr_handle {
            Some(handle) => handle.join().unwrap_or_default(),
            None => (Vec::new(), false),
        };

        let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

        Ok(CommandOutput {
            exit_code,
            stdout,
            stderr,
            stdout_truncated,
            stderr_truncated,
            timed_out,
            duration_ms,
        })
    }
}
