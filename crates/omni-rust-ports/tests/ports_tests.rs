//! Integration tests for `omni-rust-ports` capability adapters.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use omni_rust_ports::{
    ClockPort, CommandSpec, FsPort, OsClock, OsFs, OsProcessRunner, PortError, ProcessPort,
};

#[test]
fn os_clock_produces_monotonic_and_rfc3339() {
    let clock = OsClock::new();
    let t1 = clock.monotonic_ns();
    let t2 = clock.monotonic_ns();
    assert!(t2 >= t1);
    assert!(clock.now_unix_ms() > 1_700_000_000_000);
    let rfc = clock.now_rfc3339();
    assert_eq!(rfc.len(), 20);
    assert!(rfc.ends_with('Z'));
    assert_eq!(&rfc[10..11], "T");
    assert_eq!(
        omni_rust_ports::os::format_unix_secs_rfc3339(0),
        "1970-01-01T00:00:00Z"
    );
    assert_eq!(
        omni_rust_ports::os::format_unix_secs_rfc3339(1_709_164_800),
        "2024-02-29T00:00:00Z"
    );
}

#[test]
fn os_fs_roundtrip_and_dir_listing() {
    let dir = tempfile::tempdir().unwrap();
    let fs = OsFs::new();
    let nested = dir.path().join("a").join("b").join("hello.txt");
    fs.write_bytes(&nested, b"omni-rust").unwrap();
    assert!(fs.exists(&nested));
    assert_eq!(fs.read_to_string(&nested).unwrap(), "omni-rust");
    assert_eq!(fs.read_bytes(&nested).unwrap(), b"omni-rust");

    let entries = fs.read_dir(&dir.path().join("a").join("b")).unwrap();
    assert_eq!(entries, vec![nested.clone()]);

    fs.remove_file(&nested).unwrap();
    assert!(!fs.exists(&nested));
}

#[test]
fn os_process_runner_executes_argv_without_shell() {
    let runner = OsProcessRunner::new();
    // Shell metacharacters must be printed literally, proving no shell invocation.
    let spec = CommandSpec::new("/bin/echo", ["hello; echo INJECTED $(id)"]);
    let out = runner.run(&spec).unwrap();
    assert!(out.success());
    assert!(!out.timed_out);
    assert_eq!(out.stdout_lossy(), "hello; echo INJECTED $(id)\n");
}

#[test]
fn os_process_runner_rejects_empty_argv() {
    let runner = OsProcessRunner::new();
    let spec = CommandSpec {
        argv: Vec::new(),
        cwd: None,
        env_clear: false,
        env_allowlist: Vec::new(),
        env_set: Vec::new(),
        timeout_ms: 1_000,
        max_output_bytes: 1024,
        stdin: None,
    };
    assert!(matches!(
        runner.run(&spec),
        Err(PortError::InvalidCommand { .. })
    ));
}

#[test]
fn os_process_runner_handles_stdin_and_env_clear_allowlist() {
    let runner = OsProcessRunner::new();
    let mut cat_spec = CommandSpec::new("/bin/cat", Vec::<String>::new());
    cat_spec.stdin = Some(b"pipe-payload".to_vec());
    let cat_out = runner.run(&cat_spec).unwrap();
    assert!(cat_out.success());
    assert_eq!(cat_out.stdout, b"pipe-payload");

    let mut env_spec = CommandSpec::new("/usr/bin/env", Vec::<String>::new());
    env_spec.env_clear = true;
    env_spec.env_allowlist = vec!["PATH".to_owned()];
    env_spec.env_set = vec![("OMNI_RUST_TEST_KEY".to_owned(), "42".to_owned())];
    let env_out = runner.run(&env_spec).unwrap();
    assert!(env_out.success());
    let text = env_out.stdout_lossy();
    assert!(text.contains("OMNI_RUST_TEST_KEY=42"));
    assert!(!text.contains("HOME="));
}

#[test]
fn os_process_runner_enforces_timeout_via_kill() {
    let runner = OsProcessRunner::new();
    let mut spec = CommandSpec::new("/bin/sleep", ["5"]);
    spec.timeout_ms = 120;
    let out = runner.run(&spec).unwrap();
    assert!(out.timed_out);
    assert!(!out.success());
    assert_eq!(out.exit_code, None);
    assert!(out.duration_ms < 2_500, "took {}ms", out.duration_ms);
}

#[test]
fn os_process_runner_truncates_output_at_cap() {
    let runner = OsProcessRunner::new();
    let payload = "A".repeat(20_000);
    let mut spec = CommandSpec::new("/bin/cat", Vec::<String>::new());
    spec.stdin = Some(payload.into_bytes());
    spec.max_output_bytes = 512;
    let out = runner.run(&spec).unwrap();
    assert!(out.success());
    assert!(out.stdout_truncated);
    assert!(!out.stderr_truncated);
    assert_eq!(out.stdout.len(), 512);
    assert!(out.stdout.iter().all(|&b| b == b'A'));
}
