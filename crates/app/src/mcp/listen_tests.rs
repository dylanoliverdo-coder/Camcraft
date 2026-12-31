//! Pins for how a served session ends (#4252), over loopback TCP.
//! Provenance: our own std::net tests of `serve_client`. Clean-room.

use super::*;
use crate::clock::Instant;
use session::probe_readable;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};

#[path = "listen_queue_tests.rs"]
mod queue;

/// On Windows a child process can inherit the accepted socket, and
/// a second handle keeps the connection open after the listener drops
/// its own. The session end must send the end of input explicitly.
#[test]
fn an_idle_session_ends_the_connection_while_another_handle_is_open() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("timeout");
    let (server, _) = listener.accept().expect("accept");
    // What an inheriting child process holds: the same connection.
    let other_handle = server.try_clone().expect("clone");
    let (tx, _rx) = mpsc::channel();
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let idle = Duration::from_millis(100);
    let args = SessionArgs {
        tx: &tx,
        stop: &stop,
        wake: &wake,
        token: None,
        limits: SessionLimits { idle, hello: HELLO_TIMEOUT, max_session: MAX_SESSION },
    };
    let mut waiting = None;
    let end = serve_client(Stream::Tcp(server), Vec::new(), &args, None, &mut waiting).expect("served");
    assert!(matches!(end, End::Idle(_)));
    let mut reader = BufReader::new(client);
    let mut line = String::new();
    reader.read_line(&mut line).expect("idle notice");
    assert!(line.contains("idle"), "{line}");
    line.clear();
    let read = reader.read_line(&mut line);
    assert!(
        matches!(read, Ok(0)),
        "the client must read the end of input, got {read:?} {line:?}"
    );
    drop(other_handle);
}

#[test]
fn a_silent_session_is_not_cut_short_by_a_shorter_max_session() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let client = TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
    let (server, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("accept: {e}"),
        }
    };
    let (tx, _rx) = mpsc::channel();
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let args = SessionArgs {
        tx: &tx,
        stop: &stop,
        wake: &wake,
        token: None,
        limits: SessionLimits {
            idle: Duration::from_millis(200),
            hello: HELLO_TIMEOUT,
            max_session: Duration::from_millis(60),
        },
    };
    let mut waiting = None;
    let started = Instant::now();
    let end = serve_client(Stream::Tcp(server), Vec::new(), &args, Some(&Listener::Tcp(listener)), &mut waiting).expect("served");
    assert!(matches!(end, End::Idle(_)), "expected Idle, got {end:?}");
    assert!(started.elapsed() >= Duration::from_millis(180), "ended too early: {:?}", started.elapsed());
    assert!(waiting.is_none());
    drop(client);
}

#[test]
fn a_tokenless_live_session_yields_to_a_waiting_client_after_max_session() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let addr = listener.local_addr().expect("addr");
    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
    let (server, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("accept: {e}"),
        }
    };
    // The second client must already be in the accept queue. A sender
    // thread that connects at loop index 8 (about 160 ms) misses the
    // 120 ms cap, and the session ends Idle (#8887). The limits stay.
    let second = TcpStream::connect(addr).expect("second client connects");
    let (tx, _rx) = mpsc::channel();
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let sender = std::thread::spawn(move || {
        for _ in 0..20 {
            if writeln!(client, " ").is_err() || client.flush().is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        client
    });
    let args = SessionArgs {
        tx: &tx,
        stop: &stop,
        wake: &wake,
        token: None,
        limits: SessionLimits {
            idle: Duration::from_millis(120),
            hello: HELLO_TIMEOUT,
            max_session: Duration::from_millis(100),
        },
    };
    let mut waiting = None;
    let end = serve_client(Stream::Tcp(server), Vec::new(), &args, Some(&Listener::Tcp(listener)), &mut waiting).expect("served");
    assert!(matches!(end, End::Expired(_)), "expected Expired when second client waits, got {end:?}");
    assert!(waiting.is_some(), "the waiting client must be handed to accept_loop");
    let _ = sender.join();
    drop(second);
}

#[test]
fn a_disconnected_queued_client_does_not_end_the_session() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let addr = listener.local_addr().expect("addr");
    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
    let (server, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("accept: {e}"),
        }
    };
    let (tx, _rx) = mpsc::channel();
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let sender = std::thread::spawn(move || {
        for i in 0..25 {
            if i == 2 {
                // Connect and hang up immediately while queued.
                drop(TcpStream::connect(addr).expect("second client connects"));
            }
            if writeln!(client, " ").is_err() || client.flush().is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let args = SessionArgs {
        tx: &tx,
        stop: &stop,
        wake: &wake,
        token: None,
        limits: SessionLimits {
            idle: Duration::from_millis(200),
            hello: HELLO_TIMEOUT,
            max_session: Duration::from_millis(100),
        },
    };
    let mut waiting = None;
    let started = Instant::now();
    let end = serve_client(Stream::Tcp(server), Vec::new(), &args, Some(&Listener::Tcp(listener)), &mut waiting).expect("served");
    assert!(matches!(end, End::Closed), "closed queued client must not expire the session, got {end:?}");
    assert!(waiting.is_none(), "closed queued client must be dropped, not queued");
    assert!(started.elapsed() >= Duration::from_millis(400), "ended too early: {:?}", started.elapsed());
    let _ = sender.join();
}

struct MockReader(VecDeque<std::io::Result<Vec<u8>>>);

impl Read for MockReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.0.pop_front() {
            Some(Ok(bytes)) => {
                let n = bytes.len().min(buf.len());
                buf.get_mut(..n).unwrap_or_default().copy_from_slice(bytes.get(..n).unwrap_or_default());
                Ok(n)
            }
            Some(Err(e)) => Err(e),
            None => Ok(0),
        }
    }
}

#[test]
fn probe_readable_drops_reset_and_empty_eof_and_keeps_buffered_bytes() {
    let init = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n".to_vec();

    // Clean EOF with no bytes (or only whitespace) drops the queued client.
    let mut empty_eof = MockReader(VecDeque::from([Ok(Vec::new())]));
    assert!(probe_readable(&mut empty_eof).is_none());
    let mut ws_eof = MockReader(VecDeque::from([Ok(b" \r\n".to_vec()), Ok(Vec::new())]));
    assert!(probe_readable(&mut ws_eof).is_none());

    // Connection reset drops the queued client both before and after initialize bytes.
    let mut immediate_reset = MockReader(VecDeque::from([Err(Error::new(ErrorKind::ConnectionReset, "reset"))]));
    assert!(probe_readable(&mut immediate_reset).is_none());
    let mut reset_after_init = MockReader(VecDeque::from([
        Ok(init.clone()),
        Err(Error::new(ErrorKind::ConnectionReset, "reset")),
    ]));
    assert!(probe_readable(&mut reset_after_init).is_none());

    // Interrupted is retried and does not drop a waiting client.
    let mut interrupted = MockReader(VecDeque::from([
        Err(Error::new(ErrorKind::Interrupted, "intr")),
        Err(Error::new(ErrorKind::WouldBlock, "would block")),
    ]));
    assert_eq!(probe_readable(&mut interrupted), Some(Vec::new()));

    // Buffered initialize followed by WouldBlock or write-side half-close (EOF) is preserved.
    let mut waiting_with_init = MockReader(VecDeque::from([
        Ok(init.clone()),
        Err(Error::new(ErrorKind::WouldBlock, "would block")),
    ]));
    assert_eq!(probe_readable(&mut waiting_with_init), Some(init.clone()));

    let mut half_closed_with_init = MockReader(VecDeque::from([Ok(init.clone()), Ok(Vec::new())]));
    assert_eq!(probe_readable(&mut half_closed_with_init), Some(init));
}

#[test]
fn a_queued_client_that_sent_initialize_gets_its_answer() {
    for half_close in [true, false] {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("addr");
        let mut first = TcpStream::connect(addr).expect("connect first");
        first.set_read_timeout(Some(Duration::from_secs(2))).expect("timeout");
        let (server, _) = loop {
            match listener.accept() {
                Ok(pair) => break pair,
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => panic!("accept: {e}"),
            }
        };
        let (tx, rx) = mpsc::channel();
        let stop = AtomicBool::new(false);
        let wake: Wake = Box::new(|| {});
        let sender = std::thread::spawn(move || {
            let mut second = None;
            for i in 0..25 {
                if i == 3 {
                    let mut s = TcpStream::connect(addr).expect("connect second");
                    s.set_read_timeout(Some(Duration::from_secs(2))).expect("second timeout");
                    writeln!(s, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize"}}"#).expect("write init");
                    s.flush().expect("flush init");
                    if half_close {
                        s.shutdown(Shutdown::Write).expect("shutdown write");
                    }
                    second = Some(s);
                }
                if writeln!(first, " ").is_err() || first.flush().is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            second.expect("second client connected")
        });
        let args = SessionArgs {
            tx: &tx,
            stop: &stop,
            wake: &wake,
            token: None,
            limits: SessionLimits {
                idle: Duration::from_millis(200),
                hello: HELLO_TIMEOUT,
                max_session: Duration::from_millis(100),
            },
        };
        let mut waiting = None;
        let end = serve_client(Stream::Tcp(server), Vec::new(), &args, Some(&Listener::Tcp(listener)), &mut waiting).expect("served");
        assert!(matches!(end, End::Expired(_)), "half_close={half_close}: expected Expired, got {end:?}");
        let queued = waiting.take().expect("queued client preserved");
        assert!(!queued.pre_read.is_empty(), "half_close={half_close}: initialize bytes must be preserved");
        let mut second = sender.join().expect("sender");

        let responder = std::thread::spawn(move || {
            let req = rx.recv_timeout(Duration::from_secs(2)).expect("received initialize");
            assert!(req.line().contains("\"initialize\""), "unexpected request: {}", req.line());
            req.answer(Some(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#.to_owned()));
        });
        let reader_handle = std::thread::spawn(move || {
            let mut reader = BufReader::new(&mut second);
            let mut line = String::new();
            reader.read_line(&mut line).expect("read reply");
            if !half_close {
                drop(second);
            }
            line
        });
        let second_end = serve_client(queued.stream, queued.pre_read, &args, None, &mut waiting).expect("served queued");
        assert!(matches!(second_end, End::Closed), "half_close={half_close}: expected Closed, got {second_end:?}");
        responder.join().expect("responder");
        let reply = reader_handle.join().expect("reader");
        assert!(reply.contains(r#""ok":true"#), "half_close={half_close}: expected reply, got {reply:?}");
    }
}

#[test]
fn effective_max_session_respects_idle_and_zero() {
    let base = SessionLimits {
        idle: Duration::from_secs(3600),
        hello: HELLO_TIMEOUT,
        max_session: Duration::from_secs(1800),
    };
    assert_eq!(base.effective_max_session(), Duration::from_secs(3600));

    let longer_cap = SessionLimits { idle: Duration::from_secs(300), ..base };
    assert_eq!(longer_cap.effective_max_session(), Duration::from_secs(1800));

    let zero_idle = SessionLimits { idle: Duration::ZERO, ..base };
    assert_eq!(zero_idle.effective_max_session(), Duration::ZERO);

    let zero_cap = SessionLimits { max_session: Duration::ZERO, ..base };
    assert_eq!(zero_cap.effective_max_session(), Duration::ZERO);
}

#[test]
fn new_nonce_produces_distinct_values() {
    let first = link::new_nonce();
    let second = link::new_nonce();
    assert_ne!(first, second, "consecutive server challenge nonces must differ");
}

#[test]
fn a_replayed_hello_proof_against_a_new_challenge_is_refused() {
    let token = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let hello = link::hello_line_with_challenge(token, "client-1", "server-1");
    assert!(link::hello_matches_challenge(hello.as_bytes(), token, "server-1").is_some());
    assert!(link::hello_matches_challenge(hello.as_bytes(), token, "server-2").is_none());
    let plain = serde_json::json!({ "camcraft_link": link::FORMAT, "token": token, "nonce": "client-1" }).to_string();
    assert!(link::hello_matches_challenge(plain.as_bytes(), token, "server-1").is_none());
}
