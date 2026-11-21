//! A browser that goes away without closing its WebSocket must still end the
//! host's session.
//!
//! When a tab's device vanishes (Wi-Fi off, lid shut), TCP keepalive is what
//! eventually fails the bridge's read of that WebSocket. The bridge must then
//! close its loopback connection to the host, or the host goes on serving a
//! client that is gone — and on an idle second screen, nothing else would ever
//! tell it. Keepalive takes 40 s and needs the browser's packets to stop
//! arriving, which a test cannot arrange, so here the browser resets the
//! connection instead: the bridge's read fails with an I/O error, the same
//! error path a keepalive timeout takes.

use std::io::{BufReader, ErrorKind, Read};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use extender_protocol::{self as protocol, CaptureMode, ClientHello, ClientPlatform};
use extender_web_bridge::proxy_connection;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::Message as WsMessage;

#[test]
fn a_browser_whose_connection_fails_ends_the_hosts_session() {
    // Fake host: read the forwarded hello, then wait for the bridge to hang up.
    let host_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host_addr = host_listener.local_addr().unwrap().to_string();
    let (hello_tx, hello_rx) = mpsc::channel();
    let host = thread::spawn(move || {
        let (sock, _) = host_listener.accept().unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(sock);
        let _: ClientHello = protocol::read_framed(&mut reader).unwrap();
        hello_tx.send(()).unwrap();
        // Idle, like a second screen nobody is using: the host sends nothing,
        // so only the bridge closing can end this read.
        let started = Instant::now();
        let mut byte = [0u8; 1];
        let ended = match reader.read(&mut byte) {
            Ok(0) => Ok(()),
            Ok(_) => Err("unexpected bytes".to_string()),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                Err("the bridge never closed the host's connection".to_string())
            }
            Err(_) => Ok(()), // a reset is a close too
        };
        (ended, started.elapsed())
    });

    let ws_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let ws_addr = ws_listener.local_addr().unwrap();
    thread::spawn(move || {
        let (stream, _) = ws_listener.accept().unwrap();
        let _ = proxy_connection(stream, &host_addr);
    });

    let (mut ws, _) = tungstenite::connect(format!("ws://{ws_addr}/")).expect("ws connect");
    let hello = ClientHello {
        protocol_version: protocol::PROTOCOL_VERSION,
        width: 1920,
        height: 1080,
        capture_mode: CaptureMode::VirtualDisplay,
        platform: ClientPlatform::Unknown,
        pin: 0,
        device_name: String::new(),
    };
    ws.send(WsMessage::Binary(postcard::to_stdvec(&hello).unwrap())).unwrap();
    hello_rx.recv_timeout(Duration::from_secs(10)).expect("hello reached the host");

    // The browser's connection fails without a close handshake: a reset.
    match ws.get_ref() {
        MaybeTlsStream::Plain(s) => socket2::SockRef::from(s).set_linger(Some(Duration::ZERO)).unwrap(),
        _ => unreachable!("plain ws://"),
    }
    drop(ws);

    let (ended, after) = host.join().unwrap();
    ended.unwrap();
    assert!(after < Duration::from_secs(5), "took {after:?}");
}
