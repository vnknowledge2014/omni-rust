#!/usr/bin/env python3
"""Minimal local preview server for the Omni-Rust static portal (`web/`)."""
from __future__ import annotations

import argparse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(WEB_DIR), **kwargs)

    def end_headers(self) -> None:
        self.send_header("X-Content-Type-Options", "nosniff")
        super().end_headers()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8765)
    args = ap.parse_args()
    with ThreadingHTTPServer(("127.0.0.1", args.port), Handler) as srv:
        print(f"Serving Omni-Rust docs at http://127.0.0.1:{args.port}/")
        srv.serve_forever()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
