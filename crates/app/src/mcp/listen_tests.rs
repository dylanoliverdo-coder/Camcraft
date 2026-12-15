//! Pins for how a served session ends (#4252), over loopback TCP.
//! Provenance: our own std::net tests of `serve_client`. Clean-room.

use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpStream;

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
    let end = serve_client(Stream::Tcp(server), &tx, &stop, &wake, idle, None, HELLO_TIMEOUT)
        .expect("served");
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
