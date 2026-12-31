//! Per-client session loop and JSON-RPC line forwarding for `listen.rs`
//! (#183, #474, #567, #3873, #4252, #8343, #8843).

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::time::Duration;

use crate::clock::Instant;

use super::limits::{self, ReadWait, SessionLimits};
use super::link;
use super::{is_json_rpc_line, Listener, Request, Stream, Wake, CHUNK, MAX_HELLO_LINE, MAX_LINE, POLL, WRITE_TIMEOUT};

/// How a served client's session ended, for the listener's log line.
#[derive(Debug)]
pub(super) enum End {
    /// It hung up, was refused, or the app is stopping.
    Closed,
    /// It sent no complete line for the idle window.
    Idle(Duration),
    /// A tokenless live session reached its maximum lifetime while another client waited (#8343).
    Expired(Duration),
    /// Its first line was not the UI link's hello with the token (#3751).
    Refused,
}

pub(super) struct SessionArgs<'a> {
    pub tx: &'a Sender<Request>,
    pub stop: &'a AtomicBool,
    pub wake: &'a Wake,
    pub token: Option<&'a str>,
    pub limits: SessionLimits,
}

/// A client ready to be served, together with any bytes already read while
/// checking whether a queued connection was still alive (#8843).
pub(super) struct QueuedClient {
    pub stream: Stream,
    pub peer: String,
    pub pre_read: Vec<u8>,
}

impl QueuedClient {
    pub(super) fn new(stream: Stream, peer: String) -> Self {
        Self { stream, peer, pre_read: Vec::new() }
    }
}

/// One client until it hangs up, the app stops, or idle/hello expires (#567, #3873).
/// The end is sent explicitly: on Windows a child process can inherit the
/// socket, and a drop alone leaves the connection open (#4252).
pub(super) fn serve_client(
    mut stream: Stream,
    pre_read: Vec<u8>,
    args: &SessionArgs<'_>,
    listener: Option<&Listener>,
    waiting: &mut Option<QueuedClient>,
) -> std::io::Result<End> {
    let end = serve_session(&mut stream, pre_read, args, listener, waiting);
    let _ = stream.shutdown_write();
    end
}

fn serve_session(
    stream: &mut Stream,
    pre_read: Vec<u8>,
    args: &SessionArgs<'_>,
    listener: Option<&Listener>,
    waiting: &mut Option<QueuedClient>,
) -> std::io::Result<End> {
    let mut gate = args.token;
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    // #8343: emit a fresh server challenge nonce so client proofs cannot be replayed.
    let challenge = if gate.is_some() {
        let nonce = link::new_nonce();
        let _ = writeln!(writer, "{}", link::challenge_line(&nonce)).and_then(|()| writer.flush());
        Some(nonce)
    } else {
        None
    };
    let mut buf = pre_read;
    let mut chunk = [0_u8; CHUNK];
    let started = Instant::now();
    let mut active = started;
    loop {
        if args.stop.load(Ordering::Relaxed) {
            return Ok(End::Closed);
        }
        if let Some(end) = drain_buf(&mut buf, &mut gate, challenge.as_deref(), &mut active, &mut writer, args)? {
            return Ok(end);
        }
        // End an old tokenless session only when another client waits (#8343, #8843).
        if let Some(age) = args.limits.expired_age(args.token.is_none(), started)
            && let Some(listener) = listener
            && waiting.is_none()
        {
            match listener.accept() {
                Ok((next_stream, peer)) => {
                    if let Some(queued) = probe_waiting_client(next_stream, peer) {
                        *waiting = Some(queued);
                        let _ = writeln!(writer, "{}", limits::expired_notice(age)).and_then(|()| writer.flush());
                        return Ok(End::Expired(age));
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => tracing::warn!("mcp: accept while checking waiting client failed: {e}"),
            }
        }
        let left = match args.limits.read_wait(gate.is_some(), active, POLL) {
            ReadWait::Wait(d) => d,
            ReadWait::HelloRefused => {
                let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
                return Ok(End::Refused);
            }
            ReadWait::Idle(quiet) => {
                // Best effort: the write times out, and the client goes either way.
                let _ = writeln!(writer, "{}", limits::idle_notice(quiet)).and_then(|()| writer.flush());
                return Ok(End::Idle(quiet));
            }
        };
        let cap = if gate.is_some() { MAX_HELLO_LINE } else { MAX_LINE };
        stream.set_read_timeout(Some(left))?;
        // Bounded as it reads: never more than one byte past the cap.
        let room = (cap + 1).saturating_sub(buf.len()).clamp(1, CHUNK);
        let got = match chunk.get_mut(..room).map(|c| stream.read(c)) {
            Some(Ok(n)) => n,
            Some(Err(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Some(Err(e)) => return Err(e),
            None => 0,
        };
        if got == 0 {
            // End of input: a last unterminated line still counts, as
            // it does on stdio.
            if !buf.is_empty() && gate.is_none() {
                let line = std::mem::take(&mut buf);
                forward(&line, args.tx, &mut writer, args.stop, args.wake)?;
            }
            return Ok(End::Closed);
        }
        buf.extend_from_slice(chunk.get(..got).unwrap_or_default());
    }
}

/// Process every complete line in `buf` and enforce the current line cap.
/// Returns `Ok(Some(end))` when the session must close or refuse the client.
fn drain_buf(
    buf: &mut Vec<u8>,
    gate: &mut Option<&str>,
    challenge: Option<&str>,
    active: &mut Instant,
    writer: &mut Stream,
    args: &SessionArgs<'_>,
) -> std::io::Result<Option<End>> {
    // Consumed bytes leave `buf` once, after the loop (#9155).
    let mut done = 0;
    while let Some(nl) = buf.get(done..).and_then(|rest| rest.iter().position(|b| *b == b'\n')) {
        if args.stop.load(Ordering::Relaxed) {
            return Ok(Some(End::Closed));
        }
        let end = done.saturating_add(nl).saturating_add(1);
        let line = buf.get(done..end).unwrap_or_default();
        done = end;
        if let Some(want) = gate.take() {
            let server_nonce = challenge.unwrap_or("");
            let Some(proof) = link::hello_matches_challenge(line, want, server_nonce) else {
                let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
                return Ok(Some(End::Refused));
            };
            writeln!(writer, "{}", link::hello_ok(&proof))?;
            writer.flush()?;
            *active = Instant::now();
            continue;
        }
        if !forward(line, args.tx, writer, args.stop, args.wake)? {
            return Ok(Some(End::Closed));
        }
        *active = Instant::now();
    }
    buf.drain(..done);
    let cap = if gate.is_some() { MAX_HELLO_LINE } else { MAX_LINE };
    if buf.len() > cap {
        if gate.is_some() {
            let _ = writeln!(writer, "{}", link::HELLO_REFUSED).and_then(|()| writer.flush());
            return Ok(Some(End::Refused));
        }
        let refusal = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"message too long - the connection is closed"}}"#;
        writeln!(writer, "{refusal}")?;
        writer.flush()?;
        return Ok(Some(End::Closed));
    }
    Ok(None)
}

/// Check whether a queued client is still waiting (#8343, #8843).
/// Drains unread bytes in non-blocking mode so a reset is caught even after
/// `initialize`, and keeps those bytes for the next session.
fn probe_waiting_client(mut stream: Stream, peer: String) -> Option<QueuedClient> {
    let pre_read = stream.set_nonblocking(true).ok().and_then(|()| probe_readable(&mut stream));
    let Some(pre_read) = pre_read else {
        tracing::info!("mcp: queued client {peer} dropped before it was served: closed or failed");
        return None;
    };
    Some(QueuedClient { stream, peer, pre_read })
}

/// Non-blocking drain for [`probe_waiting_client`].
/// Drops clients that closed with no message or failed with a socket error
/// other than `WouldBlock`/`Interrupted`. Keeps clients that sent bytes before
/// EOF because TCP cannot tell a clean close apart from a write-only half-close
/// that still waits for an answer (#8843).
pub(super) fn probe_readable(reader: &mut impl Read) -> Option<Vec<u8>> {
    let mut pre_read = Vec::new();
    let mut chunk = [0_u8; CHUNK];
    let limit = MAX_LINE + 1;
    loop {
        let room = limit.saturating_sub(pre_read.len()).min(CHUNK);
        if room == 0 {
            return Some(pre_read);
        }
        let Some(slice) = chunk.get_mut(..room) else {
            return Some(pre_read);
        };
        match reader.read(slice) {
            Ok(0) => {
                if pre_read.iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
                return Some(pre_read);
            }
            Ok(n) => pre_read.extend_from_slice(chunk.get(..n).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Some(pre_read),
            Err(_) => return None,
        }
    }
}

/// Hand one line to the owning thread and write its answer. `Ok(false)`
/// when the session cannot go on (the app is stopping or gone, or the
/// client is not speaking JSON-RPC).
fn forward(bytes: &[u8], tx: &Sender<Request>, writer: &mut Stream, stop: &AtomicBool, wake: &Wake) -> std::io::Result<bool> {
    if !is_json_rpc_line(bytes) {
        tracing::warn!("mcp: a client sent a line that is not JSON-RPC (an HTTP request?) - connection closed");
        let refusal = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"not a JSON-RPC message - the connection is closed"}}"#;
        let _ = writeln!(writer, "{refusal}").and_then(|()| writer.flush());
        return Ok(false);
    }
    let line = String::from_utf8_lossy(bytes).into_owned();
    if line.trim().is_empty() {
        return Ok(true);
    }
    let (request, answer) = Request::pair(line);
    if tx.send(request).is_err() {
        tracing::info!("mcp: the app closed its end; ending the session");
        return Ok(false);
    }
    wake();
    loop {
        match answer.recv_timeout(POLL) {
            Ok(Some(reply)) => {
                writeln!(writer, "{reply}")?;
                writer.flush()?;
                return Ok(true);
            }
            Ok(None) => return Ok(true),
            Err(RecvTimeoutError::Timeout) if stop.load(Ordering::Relaxed) => return Ok(false),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                tracing::warn!("mcp: a request was dropped unanswered");
                return Ok(true);
            }
        }
    }
}
