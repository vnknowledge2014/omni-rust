#!/usr/bin/env python3
"""Security-hardened local preview & live companion server for Omni-Rust (`web/`).

Serves the static bilingual portal same-origin on http://127.0.0.1:<port>/ and exposes
strictly allowlisted, CSRF-protected loopback endpoints backed by the compiled
`omni-rust`, `omni-rustc`, and `omni-rustup` binaries:
  - GET  /api/status
  - POST /api/run   (borrow | lint | dst | silicon_inspect | silicon_spike |
                     receipt_verify | port_branches | port_selftest |
                     upstream_submit_test)

Security invariants:
  - Binds strictly to 127.0.0.1 (no 0.0.0.0 exposure).
  - Requires loopback Host header on all /api/* calls (blocks DNS rebinding).
  - Requires exact loopback Origin + per-process CSRF token + JSON Content-Type
    + <= 32 KiB body cap on every POST /api/* call.
  - Never executes shell commands, arbitrary CLI flags, cargo, rustc compilation
    of user code, build.rs, or proc-macros. `lint` runs pure `syn 2.x` AST parsing
    in an ephemeral temporary directory.
"""
from __future__ import annotations

import argparse
import hmac
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import time
from typing import Any

WEB_DIR = Path(__file__).resolve().parent
REPO_ROOT = WEB_DIR.parent
PUBKEY_PATH = REPO_ROOT / "docs" / "audit" / "evidence" / "self-pubkey.pem"

CSRF_TOKEN = secrets.token_urlsafe(24)
MAX_BODY_BYTES = 32768
MAX_CODE_CHARS = 16384
SUBPROCESS_TIMEOUT_S = 15.0

BORROW_SCENARIOS: dict[str, str] = {
    "e0502": json.dumps({
        "reason": "compiler-message",
        "message": {
            "code": {"code": "E0502"},
            "level": "error",
            "message": "cannot borrow `buf` as mutable because it is also borrowed as immutable",
            "spans": [
                {"file_name": "src/main.rs", "line_start": 3, "line_end": 3, "column_start": 17, "column_end": 23, "is_primary": False, "label": "immutable borrow occurs here"},
                {"file_name": "src/main.rs", "line_start": 4, "line_end": 4, "column_start": 5, "column_end": 16, "is_primary": True, "label": "mutable borrow occurs here"},
                {"file_name": "src/main.rs", "line_start": 5, "line_end": 5, "column_start": 20, "column_end": 25, "is_primary": False, "label": "immutable borrow later used here"},
            ],
        },
    }),
    "e0382": json.dumps({
        "reason": "compiler-message",
        "message": {
            "code": {"code": "E0382"},
            "level": "error",
            "message": "borrow of moved value: `payload`",
            "spans": [
                {"file_name": "src/main.rs", "line_start": 2, "line_end": 2, "column_start": 9, "column_end": 16, "is_primary": False, "label": "move occurs because `payload` has type `String`"},
                {"file_name": "src/main.rs", "line_start": 3, "line_end": 3, "column_start": 14, "column_end": 21, "is_primary": False, "label": "value moved here"},
                {"file_name": "src/main.rs", "line_start": 4, "line_end": 4, "column_start": 21, "column_end": 28, "is_primary": True, "label": "value borrowed here after move"},
            ],
        },
    }),
    "e0499": json.dumps({
        "reason": "compiler-message",
        "message": {
            "code": {"code": "E0499"},
            "level": "error",
            "message": "cannot borrow `state` as mutable more than once at a time",
            "spans": [
                {"file_name": "src/main.rs", "line_start": 3, "line_end": 3, "column_start": 15, "column_end": 25, "is_primary": False, "label": "first mutable borrow occurs here"},
                {"file_name": "src/main.rs", "line_start": 4, "line_end": 4, "column_start": 15, "column_end": 25, "is_primary": True, "label": "second mutable borrow occurs here"},
                {"file_name": "src/main.rs", "line_start": 5, "line_end": 5, "column_start": 18, "column_end": 21, "is_primary": False, "label": "first borrow later used here"},
            ],
        },
    }),
}


def find_binary(name: str) -> str | None:
    for candidate in (
        REPO_ROOT / "target" / "release" / name,
        REPO_ROOT / "target" / "debug" / name,
    ):
        if candidate.is_file():
            return str(candidate)
    return shutil.which(name)


def probe_version(path: str | None) -> str | None:
    if not path:
        return None
    try:
        proc = subprocess.run(
            [path, "--version"],
            capture_output=True,
            text=True,
            timeout=5.0,
            shell=False,
        )
        line = (proc.stdout or proc.stderr or "").strip().splitlines()
        return line[0] if line else None
    except Exception:
        return None


BINARIES = {
    "omni_rust": find_binary("omni-rust"),
    "omni_rustc": find_binary("omni-rustc"),
    "omni_rustup": find_binary("omni-rustup"),
}

VERSIONS = {k: probe_version(v) for k, v in BINARIES.items()}


def run_cmd(argv: list[str], timeout_s: float = SUBPROCESS_TIMEOUT_S) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        argv,
        capture_output=True,
        text=True,
        timeout=timeout_s,
        shell=False,
        cwd=str(REPO_ROOT),
    )
    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    return proc.returncode, proc.stdout, proc.stderr, elapsed_ms


def try_parse_json(raw: str) -> Any:
    try:
        return json.loads(raw)
    except Exception:
        return None


def make_handler(bound_port: int):
    allowed_hosts = {f"127.0.0.1:{bound_port}", f"localhost:{bound_port}"}
    allowed_origins = {f"http://127.0.0.1:{bound_port}", f"http://localhost:{bound_port}"}

    class Handler(SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(WEB_DIR), **kwargs)

        def log_message(self, fmt: str, *args) -> None:
            # Suppress noisy static asset logging while preserving API logs
            if self.path.startswith("/api/"):
                super().log_message(fmt, *args)

        def end_headers(self) -> None:
            self.send_header("X-Content-Type-Options", "nosniff")
            if self.path.startswith("/api/"):
                self.send_header("Cache-Control", "no-store")
            super().end_headers()

        def _send_json(self, status: int, payload: dict[str, Any]) -> None:
            raw = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def _check_loopback_host(self) -> bool:
            host = (self.headers.get("Host") or "").strip().lower()
            return host in allowed_hosts

        def _check_post_guards(self) -> tuple[bool, str]:
            if not self._check_loopback_host():
                return False, "Forbidden Host header (loopback only)"
            origin = (self.headers.get("Origin") or "").strip().lower()
            if origin not in allowed_origins:
                return False, "Forbidden or missing Origin header"
            csrf = self.headers.get("X-Omni-Csrf") or ""
            if not hmac.compare_digest(csrf, CSRF_TOKEN):
                return False, "Invalid or missing X-Omni-Csrf token"
            ctype = (self.headers.get("Content-Type") or "").lower()
            if not ctype.startswith("application/json"):
                return False, "Content-Type must be application/json"
            return True, ""

        def do_GET(self) -> None:
            route = self.path.split("?", 1)[0]
            if route == "/api/status":
                if not self._check_loopback_host():
                    self._send_json(403, {"error": "Forbidden Host header (loopback only)"})
                    return
                self._send_json(200, {
                    "live": True,
                    "csrf_token": CSRF_TOKEN,
                    "binaries": {k: bool(v) for k, v in BINARIES.items()},
                    "versions": VERSIONS,
                })
                return
            if route.startswith("/api/"):
                self._send_json(404, {"error": "Unknown API endpoint"})
                return

            # Strict path traversal check for static files
            rel = route.lstrip("/")
            candidate = (WEB_DIR / rel).resolve()
            if not candidate.is_relative_to(WEB_DIR):
                self._send_json(403, {"error": "Path traversal forbidden"})
                return
            if candidate.is_file() and candidate.suffix.lower() in (".mp4", ".webm", ".m4v", ".wav", ".mp3"):
                self._serve_range_file(candidate)
                return
            super().do_GET()

        def _serve_range_file(self, fpath: Path) -> None:
            file_size = fpath.stat().st_size
            ctype = self.guess_type(str(fpath)) or "application/octet-stream"
            range_hdr = self.headers.get("Range")
            if range_hdr and range_hdr.startswith("bytes="):
                spec = range_hdr[6:].split(",", 1)[0].strip()
                start_s, _, end_s = spec.partition("-")
                try:
                    if start_s == "" and end_s:
                        length = int(end_s)
                        start = max(0, file_size - length)
                        end = file_size - 1
                    else:
                        start = int(start_s)
                        end = int(end_s) if end_s else file_size - 1
                    if start < 0 or end < start or start >= file_size:
                        self.send_response(416)
                        self.send_header("Content-Range", f"bytes */{file_size}")
                        self.end_headers()
                        return
                    end = min(end, file_size - 1)
                except ValueError:
                    self.send_response(400)
                    self.end_headers()
                    return
                count = end - start + 1
                self.send_response(206)
                self.send_header("Content-Type", ctype)
                self.send_header("Accept-Ranges", "bytes")
                self.send_header("Content-Range", f"bytes {start}-{end}/{file_size}")
                self.send_header("Content-Length", str(count))
                self.end_headers()
                with fpath.open("rb") as fh:
                    fh.seek(start)
                    remaining = count
                    while remaining > 0:
                        chunk = fh.read(min(65536, remaining))
                        if not chunk:
                            break
                        self.wfile.write(chunk)
                        remaining -= len(chunk)
                return
            self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(file_size))
            self.end_headers()
            with fpath.open("rb") as fh:
                shutil.copyfileobj(fh, self.wfile)

        def do_POST(self) -> None:
            route = self.path.split("?", 1)[0]
            if route != "/api/run":
                self._send_json(404, {"error": "Unknown API endpoint"})
                return

            ok, err = self._check_post_guards()
            if not ok:
                self._send_json(403, {"error": err})
                return

            try:
                content_len = int(self.headers.get("Content-Length") or "-1")
            except ValueError:
                self._send_json(400, {"error": "Invalid Content-Length"})
                return
            if content_len < 0 or content_len > MAX_BODY_BYTES:
                self._send_json(413, {"error": f"Payload exceeds {MAX_BODY_BYTES} bytes"})
                return

            try:
                body = json.loads(self.rfile.read(content_len).decode("utf-8"))
            except Exception:
                self._send_json(400, {"error": "Malformed JSON payload"})
                return

            if not isinstance(body, dict):
                self._send_json(400, {"error": "Payload must be a JSON object"})
                return

            op = body.get("op")
            try:
                self._dispatch_op(str(op), body)
            except subprocess.TimeoutExpired:
                self._send_json(504, {"error": f"Operation '{op}' timed out after {SUBPROCESS_TIMEOUT_S}s"})
            except Exception as exc:
                self._send_json(500, {"error": f"Local runner error: {exc}"})

        def _dispatch_op(self, op: str, body: dict[str, Any]) -> None:
            if op == "borrow":
                omni_rustc = BINARIES["omni_rustc"]
                if not omni_rustc:
                    self._send_json(503, {"error": "omni-rustc binary not found"})
                    return
                scenario = str(body.get("scenario", "e0502")).lower()
                if scenario not in BORROW_SCENARIOS:
                    self._send_json(400, {"error": "Unknown borrow scenario"})
                    return
                rc, stdout, stderr, ms = run_cmd([omni_rustc, "borrow", BORROW_SCENARIOS[scenario], "--json"])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stdout": stdout[:16000],
                    "stderr": stderr[:4000],
                })
                return

            if op == "lint":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                code = body.get("code", "")
                if not isinstance(code, str) or len(code) > MAX_CODE_CHARS:
                    self._send_json(400, {"error": f"code must be a string <= {MAX_CODE_CHARS} chars"})
                    return
                crate_name = "demo-core" if body.get("crate_name") == "demo-core" else "demo-app"
                add_tokio = bool(body.get("add_tokio_dep", False))
                deps_block = '[dependencies]\ntokio = "1"\n' if add_tokio else '[dependencies]\n'
                with tempfile.TemporaryDirectory(prefix="omni_pg_lint_") as td:
                    tp = Path(td)
                    (tp / "Cargo.toml").write_text(
                        f'[package]\nname = "{crate_name}"\nversion = "0.1.0"\nedition = "2024"\n{deps_block}',
                        encoding="utf-8",
                    )
                    src_dir = tp / "src"
                    src_dir.mkdir()
                    (src_dir / "lib.rs").write_text(code, encoding="utf-8")
                    rc, stdout, stderr, ms = run_cmd([omni_rust, "lint", str(tp), "--json"])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stdout": stdout[:16000],
                    "stderr": stderr[:4000],
                })
                return

            if op == "dst":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                mode = str(body.get("mode", "skip_fsync"))
                if mode not in ("skip_fsync", "unordered_net", "fixed"):
                    self._send_json(400, {"error": "Unknown dst mode"})
                    return
                try:
                    seeds = max(1, min(500, int(body.get("seeds", 500))))
                except (TypeError, ValueError):
                    seeds = 500
                argv = [omni_rust, "dst", "--seeds", str(seeds), "--seed-start", "1"]
                if mode == "skip_fsync":
                    argv.append("--buggy")
                elif mode == "unordered_net":
                    argv.append("--buggy-net")
                argv.append("--json")
                rc, stdout, stderr, ms = run_cmd(argv)
                self._send_json(200, {
                    "op": op,
                    "mode": mode,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stderr": stderr[:4000],
                })
                return

            if op == "silicon_inspect":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                rc, stdout, stderr, ms = run_cmd([
                    omni_rust,
                    "silicon",
                    "inspect",
                    "--targets",
                    "x86_64-unknown-linux-gnu:skylake,aarch64-apple-darwin:apple-m3",
                    "--json",
                ])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stderr": stderr[:4000],
                })
                return

            if op == "silicon_spike":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                rc, stdout, stderr, ms = run_cmd([
                    omni_rust,
                    "silicon",
                    "spike",
                    "--warmup",
                    "20",
                    "--samples",
                    "50",
                    "--json",
                ])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stderr": stderr[:4000],
                })
                return

            if op == "receipt_verify":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                if not PUBKEY_PATH.is_file():
                    self._send_json(503, {"error": "self-pubkey.pem not found"})
                    return
                receipt_json = body.get("receipt_json", "")
                if not isinstance(receipt_json, str) or len(receipt_json) > MAX_CODE_CHARS:
                    self._send_json(400, {"error": f"receipt_json must be a string <= {MAX_CODE_CHARS} chars"})
                    return
                with tempfile.TemporaryDirectory(prefix="omni_pg_vc_") as td:
                    rcpt_path = Path(td) / "receipt.vc.json"
                    rcpt_path.write_text(receipt_json, encoding="utf-8")
                    rc, stdout, stderr, ms = run_cmd([
                        omni_rust,
                        "receipt",
                        "verify",
                        str(rcpt_path),
                        "--pubkey",
                        str(PUBKEY_PATH),
                        "--json",
                    ])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stdout": stdout[:8000],
                    "stderr": stderr[:4000],
                })
                return

            if op == "port_branches":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                rc, stdout, stderr, ms = run_cmd([omni_rust, "port", "branches", str(WEB_DIR / "serve.py"), "--json"])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stderr": stderr[:4000],
                })
                return

            if op == "port_selftest":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                rc, stdout, stderr, ms = run_cmd(
                    [omni_rust, "port", "selftest", "--lang", "python", "--only", "no-op-port", "--json"],
                    timeout_s=30.0,
                )
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stderr": stderr[:4000],
                })
                return

            if op == "upstream_submit_test":
                omni_rust = BINARIES["omni_rust"]
                if not omni_rust:
                    self._send_json(503, {"error": "omni-rust binary not found"})
                    return
                rc, stdout, stderr, ms = run_cmd([omni_rust, "upstream", "submit", "--json"])
                self._send_json(200, {
                    "op": op,
                    "exit_code": rc,
                    "elapsed_ms": ms,
                    "data": try_parse_json(stdout),
                    "stdout": stdout[:4000],
                    "stderr": stderr[:4000],
                })
                return

            self._send_json(400, {"error": f"Disallowed operation: {op!r}"})

    return Handler


def main() -> int:
    ap = argparse.ArgumentParser(description="Omni-Rust hardened local portal & live playground runner.")
    ap.add_argument("--port", type=int, default=8765)
    args = ap.parse_args()
    with ThreadingHTTPServer(("127.0.0.1", args.port), make_handler(args.port)) as srv:
        found = [k for k, v in BINARIES.items() if v]
        print(f"Serving Omni-Rust docs & Live Playground at http://127.0.0.1:{args.port}/")
        print(f"Live binaries detected: {', '.join(found) if found else 'none (static fallback mode)'}")
        srv.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
