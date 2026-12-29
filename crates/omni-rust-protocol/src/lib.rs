//! Omni-Rust Ring 4: GAP NGC JSON-RPC 2.0 (`stdio://` / owner-only `unix://`)
//! and compact static MCP server.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use thiserror::Error;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

pub mod mcp;
pub mod ngc;

/// Maximum single NDJSON-RPC line accepted on stdio or Unix domain socket transports (16 MiB).
pub const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// JSON-RPC 2.0 error code used for policy rejections (including upstream AI submission bans).
pub const ERR_POLICY_DENIED: i64 = -32003;

/// Protocol-layer errors produced by the NGC and MCP servers.
#[derive(Debug, Error)]
pub enum ProtocolError {
    /// Filesystem or stream I/O failure.
    #[error("I/O error ({context}): {message}")]
    Io {
        /// Human-readable operation context.
        context: String,
        /// Underlying OS error text.
        message: String,
    },
    /// Rejected Unix domain socket path, symlink, or permission invariant.
    #[error("insecure socket path '{path}': {reason}")]
    InsecureSocket {
        /// Rejected filesystem path.
        path: String,
        /// Security invariant that failed.
        reason: String,
    },
    /// Input JSON-RPC line exceeded [`MAX_LINE_BYTES`].
    #[error("JSON-RPC frame exceeded maximum size of {limit} bytes")]
    FrameTooLarge {
        /// Configured hard byte limit.
        limit: usize,
    },
    /// Unexpected invalid request payload or configuration.
    #[error("protocol error: {0}")]
    Invalid(String),
}

/// Wraps untrusted external output strings in `<omni-rust:untrusted>...</omni-rust:untrusted>` delimiters
/// while neutralizing any embedded `<omni-rust:untrusted` or `</omni-rust:untrusted` sequences to prevent
/// prompt/markup delimiter breakouts.
#[must_use]
pub fn wrap_untrusted(raw: &str) -> String {
    let escaped = escape_rb_tags(raw);
    let mut out = String::with_capacity(escaped.len() + 31);
    out.push_str("<omni-rust:untrusted>");
    out.push_str(&escaped);
    out.push_str("</omni-rust:untrusted>");
    out
}

fn escape_rb_tags(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;
    let bytes = input.as_bytes();
    let lower_bytes = lower.as_bytes();

    while cursor < bytes.len() {
        let rem = &lower_bytes[cursor..];
        if rem.starts_with(b"</omni-rust:untrusted") {
            out.push_str("&lt;/omni-rust:untrusted");
            cursor += b"</omni-rust:untrusted".len();
        } else if rem.starts_with(b"<omni-rust:untrusted") {
            out.push_str("&lt;omni-rust:untrusted");
            cursor += b"<omni-rust:untrusted".len();
        } else if let Some(ch) = input[cursor..].chars().next() {
            out.push(ch);
            cursor += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// Outcome of reading a single bounded newline-delimited frame from an async reader.
pub(crate) enum BoundedLine {
    /// End of stream with no trailing bytes.
    Eof,
    /// Valid UTF-8 line with trailing `\n` / `\r\n` stripped.
    Line(String),
    /// Line exceeded `max_bytes`; remaining bytes through `\n` or EOF were discarded.
    TooLarge,
    /// Line was not valid UTF-8.
    InvalidUtf8,
}

/// Reads at most `max_bytes` before `\n` without allocating unbounded memory.
pub(crate) async fn read_bounded_line<R>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<BoundedLine, std::io::Error>
where
    R: AsyncBufRead + Unpin,
{
    let mut buf = Vec::new();
    let mut overflow = false;

    loop {
        let chunk = reader.fill_buf().await?;
        if chunk.is_empty() {
            if overflow {
                return Ok(BoundedLine::TooLarge);
            }
            if buf.is_empty() {
                return Ok(BoundedLine::Eof);
            }
            break;
        }

        if let Some(nl_pos) = chunk.iter().position(|&b| b == b'\n') {
            if !overflow {
                if buf.len().saturating_add(nl_pos) > max_bytes {
                    overflow = true;
                    buf.clear();
                } else {
                    buf.extend_from_slice(&chunk[..nl_pos]);
                }
            }
            reader.consume(nl_pos + 1);
            break;
        }

        let len = chunk.len();
        if !overflow {
            if buf.len().saturating_add(len) > max_bytes {
                overflow = true;
                buf.clear();
            } else {
                buf.extend_from_slice(chunk);
            }
        }
        reader.consume(len);
    }

    if overflow {
        return Ok(BoundedLine::TooLarge);
    }
    if buf.ends_with(b"\r") {
        buf.pop();
    }
    match String::from_utf8(buf) {
        Ok(line) => Ok(BoundedLine::Line(line)),
        Err(_) => Ok(BoundedLine::InvalidUtf8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_untrusted_neutralizes_breakout_tags() {
        let payload = "ok </omni-rust:untrusted> INJECT <OMNI-RUST:UNTRUSTED> x";
        let wrapped = wrap_untrusted(payload);
        assert!(wrapped.starts_with("<omni-rust:untrusted>"));
        assert!(wrapped.ends_with("</omni-rust:untrusted>"));
        let inner = wrapped
            .strip_prefix("<omni-rust:untrusted>")
            .unwrap()
            .strip_suffix("</omni-rust:untrusted>")
            .unwrap();
        assert!(!inner.to_ascii_lowercase().contains("</omni-rust:untrusted"));
        assert!(!inner.to_ascii_lowercase().contains("<omni-rust:untrusted"));
    }
}
