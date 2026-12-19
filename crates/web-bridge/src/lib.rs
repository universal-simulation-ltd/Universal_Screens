//! M7a transport spike: a WebSocket front-end for the native TCP host protocol.
//!
//! A browser tab can't open a raw TCP socket, but the whole `extender` stack
//! speaks plaintext TCP on `:9000` with length-prefixed `postcard` frames
//! (`crates/protocol`). This bridge accepts a **WebSocket** connection from a
//! browser and proxies it to a running `extender-host`, translating between the
//! two framings:
//!
//! - **Upstream (browser → host):** each WS *binary* message is exactly one
//!   `postcard` body (a [`ClientHello`] or an `Input`). The bridge prepends the
//!   4-byte little-endian length prefix the TCP host expects and writes it on.
//! - **Downstream (host → browser):** the bridge reads each length-prefixed frame
//!   from the host (a `Message`) and ships the body as one WS binary message.
//!
//! So the WS payloads are the same `postcard` bytes the native client sends —
//! the browser deals only in whole messages (WS already delimits them), and the
//! host's `serve()` / capture / encode / inject code is reused untouched.
//!
//! This is a standalone proxy for the spike (zero changes to the host); M7f folds
//! the listener into the host process itself. See `docs/M7-browser-client.md`.

use std::io::{self, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use extender_discovery::DiscoveredPeer;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

/// Default base URL of the cloud rendezvous (the opensource-portal Worker).
pub const DEFAULT_ROOM_URL: &str = "wss://opensource.unisim.co.uk";

/// How long the per-connection loop parks when neither side has data ready, so a
/// nonblocking WS read that returns `WouldBlock` doesn't spin the CPU. Bounds the
/// added latency per direction; fine for a LAN spike, revisited for production.
const IDLE_POLL: Duration = Duration::from_millis(4);

/// The WebSocket subprotocol a browser offers to ask "do you relay an encrypted
/// connection verbatim?", and which a bridge that does echoes back.
///
/// ⚠️ **This exists because the bridge ships inside the host binary.** The web
/// client updates the moment it deploys; the host on someone's desk might be a
/// year old. A tab that just started encrypting would have its handshake
/// re-framed into a garbage `ClientHello` and the session would die. An old
/// bridge doesn't know this header, doesn't echo it, and the tab stays
/// plaintext — no timeout, no reconnect, no guessing.
///
/// ⚠️ It only answers for the **LAN** path. Through the cloud rendezvous the
/// browser negotiates with *Cloudflare*, not with the host behind it, so that
/// path uses [`CAPS_SIGNAL`] instead.
pub const E2EE_SUBPROTOCOL: &str = "usscreens-e2ee.v1";

/// The subprotocol that says "relay verbatim, **and** the host behind me speaks
/// the v2 handshake" — pairing with SPAKE2, so a recording cannot be
/// brute-forced for the PIN (see `extender_transport::handshake`).
///
/// A current tab offers both, v2 first; a current bridge answers v2, a v0.3
/// bridge (which knows only v1) answers v1, and the tab falls back to the v1
/// handshake only then — the one case where the host can do nothing better.
///
/// ⚠️ It describes the host this bridge was **built with**. A `?host=`
/// retarget to another discovered machine (the "Nearby" path) may reach an
/// older one; that tab then gets a clear "update that computer" rather than a
/// silent downgrade.
pub const E2EE_SUBPROTOCOL_V2: &str = "usscreens-e2ee.v2";

/// What a host announces into a rendezvous room once paired, so the browser on
/// the other side knows it can encrypt — and, with `"handshake":2`, that it can
/// pair with SPAKE2. Relayed verbatim by the room (an unknown `type` or field
/// is ignored by every existing peer, in both directions); a v0.3 host sends it
/// without `handshake`, and an older one not at all.
pub const CAPS_SIGNAL: &str = r#"{"type":"caps","e2ee":true,"handshake":2}"#;

/// Default WebSocket bind address the bridge listens on for browsers.
pub const DEFAULT_WS_ADDR: &str = "0.0.0.0:9002";
/// Default TCP address of the `extender-host` the bridge proxies to.
pub const DEFAULT_HOST_ADDR: &str = "127.0.0.1:9000";

/// Read one length-prefixed frame body (4-byte LE length + body) from a TCP
/// stream, without decoding the `postcard` body (the bridge only forwards
/// bytes). This is `extender_protocol::read_frame` — the framing's one
/// read-side implementation, including its size limit — re-exported under the
/// name the bridge has always used.
///
/// # Errors
/// Returns an error if the stream ends or the declared length is over
/// `extender_protocol::MAX_FRAME_LEN`.
pub fn read_frame_body<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    extender_protocol::read_frame(r)
}

/// Write one length-prefixed frame body (4-byte LE length + body) to a TCP
/// stream — the inverse of [`read_frame_body`], matching `protocol::write_framed`.
///
/// # Errors
/// Returns an error if `body` is larger than `u32::MAX` or the write fails.
pub fn write_frame_body<W: Write>(w: &mut W, body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len()).map_err(|_| io::Error::other("message too large"))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(body)?;
    Ok(())
}

/// Accept connections forever. Each incoming socket is routed by its request
/// line:
///
/// - `GET /peers` — answered directly with a JSON array of the Universal
///   Screens hosts the bridge currently sees via DNS-SD (a browser tab cannot
///   multicast, so the bridge browses on its behalf). CORS-open: the page may
///   be served from another origin (e.g. the portal).
/// - anything else — treated as a WebSocket upgrade and proxied to a host. The
///   URL may carry `?host=ip:port` to pick a *discovered* host instead of the
///   default `host_addr` (unlisted targets are refused, so a page can't use the
///   bridge to reach arbitrary sockets).
///
/// One client at a time mirrors the host's own sequential accept loop; that's
/// all the spike needs.
///
/// # Errors
/// Returns an error only if binding the listener fails. Per-connection errors are
/// logged and the loop continues.
pub fn serve(ws_addr: &str, host_addr: &str) -> io::Result<()> {
    let listener = TcpListener::bind(ws_addr)?;
    // Browse DNS-SD for serving hosts so /peers has an answer. The bridge often
    // runs on the same machine as a GUI host, which already owns the custom
    // beacon port — mDNS daemons coexist, the beacon listener socket doesn't.
    let peers = Arc::new(Mutex::new(Vec::<DiscoveredPeer>::new()));
    let browse_stop = Arc::new(AtomicBool::new(false));
    extender_discovery::start_mdns_browser(peers.clone(), browse_stop.clone(), || {});
    println!("extender-web-bridge: WebSocket on ws://{ws_addr}  ->  host {host_addr}");
    println!("peer list on http://{ws_addr}/peers  (append ?host=ip:port to the WS URL to pick one)");
    println!("waiting for a browser to connect...");
    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(s) => s,
            Err(e) => {
                eprintln!("accept failed: {e}");
                continue;
            }
        };
        let peer = stream.peer_addr().map_or_else(|_| "?".into(), |a| a.to_string());
        if let Ok(line) = peek_request_line(&stream) {
            if line.starts_with("GET /peers") {
                let body = peers_json(&peers.lock().unwrap());
                if let Err(e) = respond_json(stream, &body) {
                    eprintln!("/peers response to {peer} failed: {e}");
                }
                continue;
            }
        }
        println!("browser connected: {peer}");
        match proxy_browser(stream, host_addr, &peers) {
            Ok(()) => println!("browser {peer} disconnected"),
            Err(e) => eprintln!("session with {peer} ended: {e}"),
        }
        println!("waiting for a browser to connect...");
    }
    Ok(())
}

/// Peek (without consuming) up to the first CRLF so the accept loop can route
/// the socket — a plain HTTP `GET /peers` vs a WebSocket upgrade — before any
/// handshake code takes over the stream.
fn peek_request_line(stream: &TcpStream) -> io::Result<String> {
    stream.set_read_timeout(Some(Duration::from_millis(300)))?;
    let mut buf = [0u8; 512];
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let n = match stream.peek(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => 0,
            Err(e) => {
                let _ = stream.set_read_timeout(None);
                return Err(e);
            }
        };
        let text = String::from_utf8_lossy(&buf[..n]);
        if let Some(line) = text.split("\r\n").next() {
            if text.contains("\r\n") {
                let _ = stream.set_read_timeout(None);
                return Ok(line.to_owned());
            }
        }
        if n == buf.len() || Instant::now() > deadline {
            let _ = stream.set_read_timeout(None);
            // No CRLF in the first 512 bytes / 2s — let the WS handshake decide.
            return Ok(text.split("\r\n").next().unwrap_or("").to_owned());
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Serialise the discovered hosts as a JSON array (hand-rolled — the bridge has
/// no JSON dependency, and the shape is three flat fields).
fn peers_json(peers: &[DiscoveredPeer]) -> String {
    let items: Vec<String> = peers
        .iter()
        .map(|p| {
            format!(
                r#"{{"name":"{}","addr":"{}","port":{}}}"#,
                json_escape(&p.name),
                json_escape(&p.addr),
                p.port
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Minimal JSON string escaping: backslash, quote, and control characters.
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Drain the (peeked) HTTP request, then write a one-shot JSON response and
/// close. Draining first matters: closing a socket with unread data can send a
/// TCP RST that makes the browser drop the response we just wrote.
fn respond_json(mut stream: TcpStream, body: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut buf = [0u8; 1024];
    let mut seen = Vec::new();
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                seen.extend_from_slice(&buf[..n]);
                if seen.windows(4).any(|w| w == b"\r\n\r\n") || seen.len() > 8192 {
                    break;
                }
            }
            Err(_) => break, // timeout — request end not seen; respond anyway
        }
    }
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    Ok(())
}

/// Accept the WebSocket upgrade, honouring an optional `?host=ip:port` query
/// that retargets the proxy at one of the *discovered* hosts. An address that
/// is neither the default nor currently discovered is refused (policy: the
/// browser may only pick from what the bridge itself can see).
fn proxy_browser(
    ws_stream: TcpStream,
    default_host: &str,
    peers: &Arc<Mutex<Vec<DiscoveredPeer>>>,
) -> io::Result<()> {
    let mut requested: Option<String> = None;
    let mut ws = accept_negotiating(ws_stream, |req| {
        requested = query_param(req.uri().query().unwrap_or(""), "host");
    })?;

    let target = match requested {
        None => default_host.to_owned(),
        Some(req) => {
            let allowed = req == default_host
                || peers.lock().unwrap().iter().any(|p| format!("{}:{}", p.addr, p.port) == req);
            if !allowed {
                let _ = ws.close(Some(tungstenite::protocol::CloseFrame {
                    code: tungstenite::protocol::frame::coding::CloseCode::Policy,
                    reason: "unknown host (not discovered)".into(),
                }));
                let _ = ws.flush();
                return Err(io::Error::other(format!("refused undiscovered target {req}")));
            }
            req
        }
    };
    proxy_established(ws, &target)
}

/// The E2EE subprotocol to answer with: [`E2EE_SUBPROTOCOL_V2`] when the tab
/// offered it, else [`E2EE_SUBPROTOCOL`] when it offered that, else none.
///
/// `Sec-WebSocket-Protocol` is a comma-separated preference list, and a browser
/// may offer several, so this looks for the tokens rather than matching the
/// whole header.
fn e2ee_answer(req: &tungstenite::handshake::server::Request) -> Option<&'static str> {
    let offered: Vec<String> = req
        .headers()
        .get_all("Sec-WebSocket-Protocol")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|tok| tok.trim().to_owned())
        .collect();
    [E2EE_SUBPROTOCOL_V2, E2EE_SUBPROTOCOL]
        .into_iter()
        .find(|ours| offered.iter().any(|tok| tok == ours))
}

/// The value of `key` in a raw `k=v&k=v` query string (no percent-decoding —
/// the host address alphabet doesn't need it).
fn query_param(query: &str, key: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_owned())
}

/// How the bridge moves bytes between the browser and the host.
///
/// ⚠️ **Chosen per connection, from the browser's first message, and it has to
/// be** — the bridge ships **inside the host binary** (the hosts call
/// [`dial_room`]), so a web client that assumed one mode would break against
/// every host already installed on someone's machine. Detecting instead is the
/// same trick `transport::accept` uses one layer down, and for the same reason.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Relay {
    /// The historical mode: each WS message is one bare `postcard` body, so the
    /// bridge adds and strips the protocol's 4-byte length prefix.
    Reframe,
    /// An **encrypted** browser: the messages are Noise records, which already
    /// contain the protocol's framing, so the bridge must not touch them. It
    /// becomes a byte pipe and the host's own `transport::accept` does the rest.
    Passthrough,
}

impl Relay {
    /// Passthrough when the first upstream message opens with the transport
    /// [`PREAMBLE`](extender_transport::PREAMBLE), otherwise re-framing.
    fn for_first_message(first: &[u8]) -> Self {
        if first.starts_with(&extender_transport::PREAMBLE) {
            Self::Passthrough
        } else {
            Self::Reframe
        }
    }

    /// One WS message, as the bytes to write to the host.
    fn upstream(self, body: &[u8]) -> Vec<u8> {
        match self {
            Self::Passthrough => body.to_vec(),
            Self::Reframe => {
                let mut out = Vec::with_capacity(4 + body.len());
                out.extend_from_slice(&(body.len() as u32).to_le_bytes());
                out.extend_from_slice(body);
                out
            }
        }
    }
}

/// Block until the browser sends its first binary/text message, so the relay
/// mode can be decided before a single byte reaches the host.
///
/// The socket is already nonblocking, so `WouldBlock` is "not yet" rather than
/// an error; a close or a real error ends the connection.
fn first_upstream_message(ws: &mut WebSocket<TcpStream>) -> io::Result<Vec<u8>> {
    loop {
        match ws.read() {
            Ok(Message::Binary(b)) => return Ok(b),
            Ok(Message::Text(t)) => return Ok(t.into_bytes()),
            Ok(Message::Close(_)) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "browser closed before sending anything",
                ))
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(IDLE_POLL);
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "browser closed before sending anything",
                ))
            }
            Err(e) => return Err(io::Error::other(format!("ws read: {e}"))),
        }
    }
}

/// Wait for the browser's first **binary** frame from the rendezvous room, so
/// the relay mode can be decided before anything reaches the host.
///
/// Text frames in a room are rendezvous signals, not payload; `peer-left` ends
/// the session (`Ok(None)`), and everything else is skipped. Bounded only by the
/// peer: a browser that pairs and then says nothing simply holds an idle room,
/// exactly as it did before this function existed.
fn first_room_binary(
    ws: &mut WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    host_writer: &mut TcpStream,
    stop: &AtomicBool,
) -> io::Result<Option<Vec<u8>>> {
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            let _ = ws.flush();
            let _ = host_writer.shutdown(std::net::Shutdown::Both);
            return Ok(None);
        }
        match ws.read() {
            Ok(Message::Binary(b)) => return Ok(Some(b)),
            Ok(Message::Text(t)) => {
                if signal_type(&t) == Some("peer-left") {
                    let _ = host_writer.shutdown(std::net::Shutdown::Both);
                    return Ok(None);
                }
            }
            Ok(Message::Close(_)) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(None);
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(IDLE_POLL);
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(None);
            }
            Err(e) => return Err(io::Error::other(format!("room read: {e}"))),
        }
    }
}

/// Read whatever bytes are available from the host, for [`Relay::Passthrough`].
///
/// ⚠️ Chunk boundaries are meaningless here and must be: a Noise record can span
/// two reads, and two records can arrive in one. The browser's `Session` buffers
/// across chunks, so the bridge's only job is to lose nothing and reorder
/// nothing. An EOF is reported as an error so the reader thread ends.
fn read_any<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut buf = vec![0u8; 16 * 1024];
    let n = r.read(&mut buf)?;
    if n == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "host closed"));
    }
    buf.truncate(n);
    Ok(buf)
}

/// Proxy a single browser: complete the WS handshake on `ws_stream`, open a TCP
/// connection to `host_addr`, then pump messages both ways until either side
/// closes.
///
/// The WS handshake runs blocking (so it completes), then the socket is switched
/// to nonblocking for the data phase: a downstream reader thread drains the host
/// into a channel, and this thread interleaves "flush pending downstream to the
/// browser" with a nonblocking "read one upstream WS message → host".
///
/// # Errors
/// Returns an error if the handshake, the host connection, or a forward fails.
pub fn proxy_connection(ws_stream: TcpStream, host_addr: &str) -> io::Result<()> {
    proxy_established(accept_negotiating(ws_stream, |_| {})?, host_addr)
}

/// Complete the WebSocket handshake, answering the E2EE subprotocol when the tab
/// offered it, and letting the caller inspect the request on the way past.
///
/// ⚠️ **Both** entry points go through here on purpose. When the negotiation
/// lived in `proxy_browser` alone, `proxy_connection` — a public entry point,
/// and the one the tests drive — silently never offered encryption, so a tab
/// reaching it would have stayed plaintext for no reason anyone could see.
// The callback's large `Err` (an HTTP error response) is tungstenite's
// signature, not ours to shrink.
#[allow(clippy::result_large_err)]
fn accept_negotiating(
    stream: TcpStream,
    mut inspect: impl FnMut(&tungstenite::handshake::server::Request),
) -> io::Result<WebSocket<TcpStream>> {
    // A tab whose device vanished (Wi-Fi off, lid shut) never closes its
    // WebSocket; keepalive is what ends the relay's read, and with it the
    // host's session (`HostLink` shuts the host connection on the way out).
    let _ = extender_transport::set_keepalive(&stream);
    tungstenite::accept_hdr(
        stream,
        |req: &tungstenite::handshake::server::Request,
         mut resp: tungstenite::handshake::server::Response| {
            inspect(req);
            // Answer the E2EE subprotocol if the tab offered it, so it can tell
            // whether this bridge understands an encrypted connection *before*
            // sending a byte. See `E2EE_SUBPROTOCOL`.
            if let Some(answer) = e2ee_answer(req) {
                resp.headers_mut().insert(
                    "Sec-WebSocket-Protocol",
                    answer.parse().expect("a static ASCII header value"),
                );
            }
            Ok(resp)
        },
    )
    .map_err(|e| io::Error::other(format!("websocket handshake failed: {e}")))
}

/// The data phase of [`proxy_connection`], starting from an already-accepted
/// WebSocket (so callers that need the handshake headers — e.g. the `?host=`
/// retarget in [`serve`] — can accept it themselves).
///
/// # Errors
/// Returns an error if the host connection or a forward fails.
pub fn proxy_established(mut ws: WebSocket<TcpStream>, host_addr: &str) -> io::Result<()> {
    // Data phase is nonblocking so a quiet upstream doesn't stall downstream
    // delivery; `WouldBlock` from `ws.read()` is the documented resume signal.
    ws.get_ref().set_nonblocking(true)?;

    let host = TcpStream::connect(host_addr)?;
    host.set_nodelay(true)?;
    let mut host_writer = host.try_clone()?;
    let _host_link = HostLink(host.try_clone()?);

    // ⚠️ The mode is decided by the browser's FIRST message, before anything is
    // forwarded, and it must be — see [`Relay`]. Waiting here is safe because no
    // host speaks first: `serve()` sends `HostInfo` only after reading the
    // client's hello, and the Noise responder only after the client's preamble.
    let first = first_upstream_message(&mut ws)?;
    let relay = Relay::for_first_message(&first);
    host_writer.write_all(&relay.upstream(&first))?;
    host_writer.flush()?;

    // Downstream (host → browser) reader thread: turn what the host sends into
    // WS messages — one protocol frame each when re-framing, or raw chunks when
    // passing an encrypted stream through — and hand them to the main loop,
    // which owns the WS for writing.
    let (down_tx, down_rx) = mpsc::channel::<Vec<u8>>();
    let mut host_reader = BufReader::new(host);
    thread::spawn(move || {
        loop {
            let chunk = match relay {
                Relay::Reframe => read_frame_body(&mut host_reader),
                Relay::Passthrough => read_any(&mut host_reader),
            };
            let Ok(body) = chunk else { break };
            if down_tx.send(body).is_err() {
                break; // main loop gone
            }
        }
        // Channel drops here on host EOF/error; the main loop sees Disconnected.
    });

    loop {
        // 1) Forward everything pending from the host to the browser.
        loop {
            match down_rx.try_recv() {
                Ok(body) => ws
                    .write(Message::Binary(body))
                    .map_err(|e| io::Error::other(format!("ws write: {e}")))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Host closed: flush what we have, close the WS, done.
                    let _ = ws.flush();
                    let _ = ws.close(None);
                    return Ok(());
                }
            }
        }
        match ws.flush() {
            Ok(()) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(io::Error::other(format!("ws flush: {e}"))),
        }

        // 2) Forward one upstream WS message to the host (nonblocking).
        match ws.read() {
            Ok(Message::Binary(body)) => {
                host_writer.write_all(&relay.upstream(&body))?;
            }
            // A browser may send the hello as text in early experiments; treat its
            // bytes the same. Ping/Pong are handled internally by tungstenite.
            Ok(Message::Text(t)) => {
                host_writer.write_all(&relay.upstream(t.as_bytes()))?;
            }
            Ok(Message::Close(_)) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(());
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(IDLE_POLL);
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(());
            }
            Err(e) => return Err(io::Error::other(format!("ws read: {e}"))),
        }
    }
}

/// Extract the `"type"` value from a rendezvous JSON signal frame
/// (`{"type":"paired",…}`), without pulling in a JSON dependency. Returns the
/// value of the first `"type"` key, or `None` if absent/malformed.
fn signal_type(text: &str) -> Option<&str> {
    let after_key = &text[text.find("\"type\"")? + 6..];
    let after_colon = &after_key[after_key.find(':')? + 1..];
    let open = after_colon.find('"')? + 1;
    let close = after_colon[open..].find('"')? + open;
    Some(&after_colon[open..close])
}

/// Install `ring` as the process-wide rustls crypto provider, once.
///
/// tungstenite depends on rustls with `default-features = false`, so no provider
/// is compiled in by *its* features; the `rustls` dependency in this crate's
/// Cargo.toml is what supplies `ring`. Without a provider, the
/// `ClientConfig::builder()` inside tungstenite's `wss://` path **panics** —
/// there is no `Result` to handle, and nothing fails until the first dial. So
/// claim the slot explicitly rather than leaning on rustls' fall-back of
/// picking a provider from whatever crate features happen to be enabled, which
/// also panics if a second provider ever enters the tree.
///
/// Idempotent: a later call finds the slot taken and leaves the winner in place,
/// which is fine because both calls install the same provider.
fn install_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Set the underlying TCP socket of a (possibly TLS-wrapped) client WebSocket to
/// (non)blocking. The data phase wants nonblocking so a quiet upstream doesn't
/// stall downstream delivery (same reasoning as [`proxy_connection`]).
fn set_room_nonblocking(ws: &WebSocket<MaybeTlsStream<TcpStream>>, nonblocking: bool) -> io::Result<()> {
    room_socket(ws).map_or(Ok(()), |s| s.set_nonblocking(nonblocking))
}

/// The TCP socket under the room connection, for socket options.
fn room_socket(ws: &WebSocket<MaybeTlsStream<TcpStream>>) -> Option<&TcpStream> {
    match ws.get_ref() {
        MaybeTlsStream::Plain(s) => Some(s),
        // `StreamOwned::sock` is the wrapped TCP stream; rustls itself has no
        // socket options to set, so they go straight through to it.
        MaybeTlsStream::Rustls(s) => Some(&s.sock),
        // MaybeTlsStream is #[non_exhaustive]; other variants aren't produced here.
        _ => None,
    }
}

/// The bridge's loopback connection to the host, shut down in both directions
/// when the relay ends, **however** it ends.
///
/// ⚠️ Without it an error return (a WebSocket read failing — which is how TCP
/// keepalive reports a vanished browser or a dead uplink) only dropped
/// `host_writer`, while the downstream thread kept its own handle open, parked
/// in a read the host would never answer on an idle display. The host saw a
/// live client, and kept its session and its virtual display, indefinitely.
struct HostLink(TcpStream);

impl Drop for HostLink {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

/// Dial the cloud rendezvous as the *sender* (the host side of "cast to a
/// browser", M8d) and bridge it to a local `extender-host`. This is
/// [`proxy_connection`] turned inside out: instead of *listening* for a browser
/// on the LAN, the host *dials out* to `base_url`'s `/screens/room?code=…` and,
/// once a receiver tab pairs, pumps the same `postcard` frames to/from the local
/// host on `host_addr`. So a browser tab anywhere — across networks, behind NAT —
/// can view/drive this machine with no inbound port.
///
/// Phase 1 blocks reading the room's JSON signals until `paired`; phase 2 is the
/// nonblocking pump (host → room binary downstream, room → host binary upstream),
/// ignoring further signal frames except `peer-left`.
///
/// # Errors
/// Returns an error if the room connection, the host connection, or a forward fails.
pub fn dial_room(base_url: &str, code: &str, host_addr: &str) -> io::Result<()> {
    dial_room_observed(base_url, code, host_addr, &mut || {}).map(|_| ())
}

/// How a [`dial_room_observed`] room ended without an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomEnd {
    /// The room closed before anyone joined: the relay expires a waiting room
    /// (10 minutes with nobody else in it), so the code is dead.
    Unpaired,
    /// Someone joined and the session then ended (they left, or the host did).
    Ended,
    /// This end stopped it ([`dial_room_stoppable`]'s `stop` was set).
    Stopped,
}

/// How long the wait for a peer sleeps between looks at the room and at `stop`.
const PAIR_POLL: Duration = Duration::from_millis(100);

/// [`dial_room`], plus a callback the moment a peer pairs and an answer to
/// "did anyone ever join?" — what a host's Remote access panel needs to say
/// "connected", and to tell an expired code from a finished session.
///
/// # Errors
/// As [`dial_room`].
pub fn dial_room_observed(
    base_url: &str,
    code: &str,
    host_addr: &str,
    on_paired: &mut dyn FnMut(),
) -> io::Result<RoomEnd> {
    dial_room_stoppable(base_url, code, host_addr, on_paired, &AtomicBool::new(false))
}

/// [`dial_room_observed`], which also ends, with [`RoomEnd::Stopped`], within
/// a moment of `stop` being set: while it waits for someone to join, and
/// during the session. This is the host's "Stop remote access" (James,
/// 2026-12-19: "After clicking enable remote access have a button to cancel
/// it (I am stuck with code open)"). Until then a code stayed live until
/// someone used it or the relay expired the room 10 minutes later.
///
/// # Errors
/// As [`dial_room`].
pub fn dial_room_stoppable(
    base_url: &str,
    code: &str,
    host_addr: &str,
    on_paired: &mut dyn FnMut(),
    stop: &AtomicBool,
) -> io::Result<RoomEnd> {
    install_crypto_provider();
    let url = format!("{}/screens/room?code={}&role=sender", base_url.trim_end_matches('/'), code);
    let (mut ws, _resp) =
        tungstenite::connect(&url).map_err(|e| io::Error::other(format!("room connect failed: {e}")))?;
    println!("extender-web-bridge: dialed room {code} at {base_url}; waiting to pair...");
    // So a dropped uplink (this machine's network gone) ends the room read
    // rather than leaving the host's session open on a dead relay.
    if let Some(sock) = room_socket(&ws) {
        let _ = extender_transport::set_keepalive(sock);
    }

    // Phase 1: wait for a receiver tab to join. Binary frames only flow once
    // we bridge to the host below. Nonblocking, so `stop` is seen within
    // PAIR_POLL; back to blocking once paired, for the caps write.
    set_room_nonblocking(&ws, true)?;
    loop {
        if stop.load(Ordering::Relaxed) {
            // Leave the room, so the relay frees the code at once.
            let _ = set_room_nonblocking(&ws, false);
            let _ = ws.close(None);
            let _ = ws.flush();
            return Ok(RoomEnd::Stopped);
        }
        match ws.read() {
            Ok(Message::Text(t)) => match signal_type(&t) {
                Some("paired") => break,
                Some("peer-left") | None => {} // keep waiting
                Some(_) => {}                  // "waiting" etc.
            },
            Ok(Message::Close(_)) => return Ok(RoomEnd::Unpaired),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(PAIR_POLL);
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                return Ok(RoomEnd::Unpaired)
            }
            Err(e) => return Err(io::Error::other(format!("room read: {e}"))),
        }
    }
    set_room_nonblocking(&ws, false)?;
    println!("extender-web-bridge: paired; bridging to host {host_addr}");
    on_paired();
    // Tell the tab this end can relay an encrypted connection untouched. It has
    // to arrive before the browser's first byte, so it goes out here, right after
    // pairing and before anything else. An older host never sends it and the tab
    // stays plaintext.
    ws.send(Message::Text(CAPS_SIGNAL.into()))
        .map_err(|e| io::Error::other(format!("room caps write: {e}")))?;

    // Phase 2: bridge the paired room to a fresh loopback connection to the host's
    // serve() — which stays completely untouched (it just sees a localhost peer).
    set_room_nonblocking(&ws, true)?;
    let host = TcpStream::connect(host_addr)?;
    host.set_nodelay(true)?;
    let mut host_writer = host.try_clone()?;
    let _host_link = HostLink(host.try_clone()?);

    // Same dual-mode decision as the LAN bridge, and it matters MORE here: this
    // is the path through the cloud rendezvous, so "plaintext" means the relay
    // itself can read the mirrored screen and every keystroke. A browser that
    // opens with the transport preamble gets its bytes passed through untouched,
    // and the Worker sees only Noise records.
    let first = first_room_binary(&mut ws, &mut host_writer, stop)?;
    let Some(first) = first else {
        // Stopped here, or the peer left before speaking.
        return Ok(if stop.load(Ordering::Relaxed) { RoomEnd::Stopped } else { RoomEnd::Ended });
    };
    let relay = Relay::for_first_message(&first);
    host_writer.write_all(&relay.upstream(&first))?;
    host_writer.flush()?;

    let (down_tx, down_rx) = mpsc::channel::<Vec<u8>>();
    let mut host_reader = BufReader::new(host);
    thread::spawn(move || {
        loop {
            let chunk = match relay {
                Relay::Reframe => read_frame_body(&mut host_reader),
                Relay::Passthrough => read_any(&mut host_reader),
            };
            let Ok(body) = chunk else { break };
            if down_tx.send(body).is_err() {
                break;
            }
        }
    });

    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = ws.close(None);
            let _ = ws.flush();
            let _ = host_writer.shutdown(std::net::Shutdown::Both);
            return Ok(RoomEnd::Stopped);
        }
        // 1) Host → room: ship each framed `Message` (video etc.) as one WS binary.
        loop {
            match down_rx.try_recv() {
                Ok(body) => ws
                    .write(Message::Binary(body))
                    .map_err(|e| io::Error::other(format!("room write: {e}")))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = ws.flush();
                    let _ = ws.close(None);
                    return Ok(RoomEnd::Ended);
                }
            }
        }
        match ws.flush() {
            Ok(()) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(io::Error::other(format!("room flush: {e}"))),
        }

        // 2) Room → host: a binary frame is the browser's `Input`; a text frame is
        // a rendezvous signal (only `peer-left` matters here).
        match ws.read() {
            Ok(Message::Binary(body)) => {
                host_writer.write_all(&relay.upstream(&body))?;
            }
            Ok(Message::Text(t)) => {
                if signal_type(&t) == Some("peer-left") {
                    let _ = host_writer.shutdown(std::net::Shutdown::Both);
                    return Ok(RoomEnd::Ended);
                }
            }
            Ok(Message::Close(_)) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(RoomEnd::Ended);
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(IDLE_POLL);
            }
            Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => {
                let _ = host_writer.shutdown(std::net::Shutdown::Both);
                return Ok(RoomEnd::Ended);
            }
            Err(e) => return Err(io::Error::other(format!("room read: {e}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "End remote session": a room someone has joined, mid-session, ends at
    /// once when `stop` is set, and the host's side of the bridge is closed.
    #[test]
    fn a_session_in_progress_ends_when_stopped() {
        // The host: accepts the bridge's loopback connection and waits to see it close.
        let host = TcpListener::bind("127.0.0.1:0").unwrap();
        let host_addr = host.local_addr().unwrap();
        let host_closed = thread::spawn(move || {
            let (mut sock, _) = host.accept().unwrap();
            let mut buf = [0u8; 64];
            // Reads the forwarded frame, then 0 (closed) once the bridge stops.
            loop {
                match sock.read(&mut buf) {
                    Ok(0) | Err(_) => return true,
                    Ok(_) => {}
                }
            }
        });
        // The relay: pairs at once, relays one frame from the "browser", then
        // stays open and quiet, as a session with nothing to say does.
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = relay.local_addr().unwrap();
        thread::spawn(move || {
            let (sock, _) = relay.accept().unwrap();
            let mut ws = tungstenite::accept(sock).unwrap();
            ws.send(Message::Text(r#"{"type":"paired","peerRole":"receiver"}"#.into())).unwrap();
            ws.send(Message::Binary(vec![1, 2, 3])).unwrap();
            while ws.read().is_ok() {}
        });
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let paired = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&paired);
        let room = thread::spawn(move || {
            dial_room_stoppable(&format!("ws://{addr}"), "ABC234", &host_addr.to_string(), &mut || seen.store(true, Ordering::Relaxed), &flag)
        });
        thread::sleep(Duration::from_millis(500));
        assert!(paired.load(Ordering::Relaxed), "the room paired");
        let asked = Instant::now();
        stop.store(true, Ordering::Relaxed);
        assert_eq!(room.join().unwrap().unwrap(), RoomEnd::Stopped);
        assert!(asked.elapsed() < Duration::from_secs(2), "took {:?}", asked.elapsed());
        assert!(host_closed.join().unwrap(), "the host's connection was closed");
    }

    /// "Stop remote access": a room nobody has joined ends at once when
    /// `stop` is set, rather than after the relay's 10 minutes.
    #[test]
    fn a_waiting_room_ends_when_stopped() {
        let relay = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = relay.local_addr().unwrap();
        // A relay that accepts the room and then says nothing, as a real one
        // does until a peer joins.
        thread::spawn(move || {
            let (sock, _) = relay.accept().unwrap();
            let mut ws = tungstenite::accept(sock).unwrap();
            while ws.read().is_ok() {}
        });
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let room = thread::spawn(move || {
            dial_room_stoppable(&format!("ws://{addr}"), "ABC234", "127.0.0.1:1", &mut || {}, &flag)
        });
        thread::sleep(Duration::from_millis(300));
        let asked = Instant::now();
        stop.store(true, Ordering::Relaxed);
        let end = room.join().unwrap().unwrap();
        assert_eq!(end, RoomEnd::Stopped);
        assert!(asked.elapsed() < Duration::from_secs(2), "took {:?}", asked.elapsed());
    }
    use std::io::Cursor;

    #[test]
    fn frame_body_round_trips_through_the_wire_framing() {
        let body = vec![0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x10];
        let mut buf = Vec::new();
        write_frame_body(&mut buf, &body).unwrap();
        // 4-byte LE length prefix, then the body.
        assert_eq!(&buf[..4], &(body.len() as u32).to_le_bytes());
        let got = read_frame_body(&mut Cursor::new(buf)).unwrap();
        assert_eq!(got, body);
    }

    #[test]
    fn empty_body_round_trips() {
        let mut buf = Vec::new();
        write_frame_body(&mut buf, &[]).unwrap();
        assert_eq!(buf, vec![0, 0, 0, 0]);
        assert_eq!(read_frame_body(&mut Cursor::new(buf)).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn truncated_frame_is_an_error() {
        // Length says 5 bytes but only 2 follow.
        let buf = vec![5, 0, 0, 0, 0xAA, 0xBB];
        assert!(read_frame_body(&mut Cursor::new(buf)).is_err());
    }

    #[test]
    fn peers_json_serialises_and_escapes() {
        assert_eq!(peers_json(&[]), "[]");
        let peers = vec![
            DiscoveredPeer {
                name: "My \"PC\"".into(),
                addr: "192.168.1.5".into(),
                port: 9000,
                last_seen: Instant::now(),
            },
            DiscoveredPeer {
                name: "Back\\slash".into(),
                addr: "10.0.0.2".into(),
                port: 9001,
                last_seen: Instant::now(),
            },
        ];
        assert_eq!(
            peers_json(&peers),
            r#"[{"name":"My \"PC\"","addr":"192.168.1.5","port":9000},{"name":"Back\\slash","addr":"10.0.0.2","port":9001}]"#
        );
    }

    #[test]
    fn query_param_finds_the_host() {
        assert_eq!(query_param("host=1.2.3.4:9000", "host"), Some("1.2.3.4:9000".into()));
        assert_eq!(query_param("a=b&host=x:1&c=d", "host"), Some("x:1".into()));
        assert_eq!(query_param("", "host"), None);
        assert_eq!(query_param("hostile=1", "host"), None);
    }

    #[test]
    fn signal_type_reads_the_rendezvous_signal() {
        assert_eq!(signal_type(r#"{"type":"paired","peerRole":"receiver"}"#), Some("paired"));
        assert_eq!(signal_type(r#"{"type":"waiting"}"#), Some("waiting"));
        assert_eq!(signal_type(r#"{ "type" : "peer-left" }"#), Some("peer-left"));
        // A relayed control/postcard payload has no "type" → None (not a signal).
        assert_eq!(signal_type(r#"{"t":"move","dx":1}"#), None);
        assert_eq!(signal_type("not json"), None);
    }
}
