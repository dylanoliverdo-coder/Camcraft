//! Pins for the client that waits while another is served (#9155).
//! Provenance: our own std::net tests of `accept_loop` and `serve_client`. Clean-room.

use super::*;
use std::sync::{Mutex, PoisonError};

const INIT: &str = r#"{"jsonrpc":"2.0","id":2,"method":"initialize"}"#;
const FIRST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
const WAIT: Duration = Duration::from_secs(5);
/// The idle window, and so the effective session age limit.
const LIMIT: Duration = Duration::from_millis(200);

fn limits() -> SessionLimits {
    SessionLimits { idle: LIMIT, hello: HELLO_TIMEOUT, max_session: LIMIT / 2 }
}

/// A listener set up as `listen_with_idle` does it.
fn nonblocking_listener() -> (TcpListener, SocketAddr) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let addr = listener.local_addr().expect("addr");
    (listener, addr)
}

fn send(addr: SocketAddr, line: &str) -> TcpStream {
    let mut client = TcpStream::connect(addr).expect("connect");
    client.set_read_timeout(Some(WAIT)).expect("timeout");
    writeln!(client, "{line}").expect("write");
    client
}

fn read_line(reader: &mut impl BufRead) -> String {
    let mut line = String::new();
    reader.read_line(&mut line).expect("read line");
    line
}

/// Ends the listener thread also when an assertion fails.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
fn accept_loop_hands_the_probed_bytes_to_the_waiting_client() {
    let (listener, addr) = nonblocking_listener();
    let first = send(addr, FIRST);
    let (tx, rx) = mpsc::channel::<Request>();
    let stop = Arc::new(AtomicBool::new(false));
    let guard = StopOnDrop(Arc::clone(&stop));
    let flag = Arc::clone(&stop);
    let thread = std::thread::spawn(move || {
        let wake: Wake = Box::new(|| {});
        let args = SessionArgs { tx: &tx, stop: &flag, wake: &wake, token: None, limits: limits() };
        accept_loop(&Listener::Tcp(listener), &args);
    });

    // While this request is unanswered the session thread cannot probe.
    let held = rx.recv_timeout(WAIT).expect("first request");
    let second = send(addr, INIT);
    // Only lets the session pass its age limit.
    std::thread::sleep(LIMIT * 2);
    held.answer(Some(r#"{"id":1,"result":"first"}"#.to_owned()));

    let mut first = BufReader::new(first);
    let reply = read_line(&mut first);
    assert!(reply.contains("first"), "{reply}");
    let notice = read_line(&mut first);
    assert!(notice.contains("another client waited"), "{notice}");

    let init = rx.recv_timeout(WAIT).expect("the queued client's initialize reaches the app");
    assert!(init.line().contains("initialize"), "{}", init.line());
    init.answer(Some(r#"{"id":2,"result":"second"}"#.to_owned()));
    let reply = read_line(&mut BufReader::new(second));
    assert!(reply.contains("second"), "{reply}");

    drop(guard);
    thread.join().expect("listener thread");
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_queued_client_that_the_probe_drops_is_logged() {
    let (listener, addr) = nonblocking_listener();
    let _first = send(addr, FIRST);
    let (server, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("accept: {e}"),
        }
    };
    // Queued, and closed before it sent anything.
    let gone = TcpStream::connect(addr).expect("connect second");
    let gone_peer = gone.local_addr().expect("peer").to_string();
    drop(gone);

    let (tx, rx) = mpsc::channel::<Request>();
    let responder = std::thread::spawn(move || {
        let held = rx.recv_timeout(WAIT).expect("first request");
        // Only lets the session pass its age limit.
        std::thread::sleep(LIMIT * 2);
        held.answer(None);
    });
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let args = SessionArgs { tx: &tx, stop: &stop, wake: &wake, token: None, limits: limits() };
    let out = Captured::default();
    let writer = out.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    // `tracing` caches callsite interest for the whole process. With only one
    // dispatcher alive, a parallel test that reaches the same line first, with
    // no subscriber, would cache "never". A second one prevents that.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let mut waiting = None;
    let end = tracing::subscriber::with_default(subscriber, || {
        serve_client(Stream::Tcp(server), Vec::new(), &args, Some(&Listener::Tcp(listener)), &mut waiting)
    })
    .expect("served");
    responder.join().expect("responder");

    assert!(matches!(end, End::Idle(_)), "expected Idle, got {end:?}");
    assert!(waiting.is_none(), "the closed client must not be queued");
    let log = String::from_utf8_lossy(&out.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned();
    let dropped = format!("queued client {gone_peer} dropped");
    assert!(log.contains(&dropped), "no {dropped:?} in the log: {log:?}");
}

#[test]
fn saved_lines_and_a_split_last_line_reach_the_app_once_and_in_order() {
    let (listener, addr) = nonblocking_listener();
    let mut client = TcpStream::connect(addr).expect("connect");
    let (server, _) = loop {
        match listener.accept() {
            Ok(pair) => break pair,
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("accept: {e}"),
        }
    };
    let pre_read = b"{\"id\":1}\n{\"id\":2}\n{\"id\"".to_vec();
    writeln!(client, ":3}}").expect("write rest");
    client.shutdown(Shutdown::Write).expect("shutdown write");

    let (tx, rx) = mpsc::channel::<Request>();
    let responder = std::thread::spawn(move || {
        let mut lines = Vec::new();
        while let Ok(request) = rx.recv_timeout(WAIT) {
            lines.push(request.line().trim_end().to_owned());
            request.answer(None);
        }
        lines
    });
    let stop = AtomicBool::new(false);
    let wake: Wake = Box::new(|| {});
    let limits = SessionLimits { idle: WAIT, hello: HELLO_TIMEOUT, max_session: MAX_SESSION };
    let args = SessionArgs { tx: &tx, stop: &stop, wake: &wake, token: None, limits };
    let end = serve_client(Stream::Tcp(server), pre_read, &args, None, &mut None).expect("served");
    drop(tx);
    assert!(matches!(end, End::Closed), "expected Closed, got {end:?}");
    let lines = responder.join().expect("responder");
    assert_eq!(lines, [r#"{"id":1}"#, r#"{"id":2}"#, r#"{"id":3}"#]);
}
