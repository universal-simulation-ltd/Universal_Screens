//! macOS host: GUI window (no-arg) or headless TCP server (with a bind address).
//!
//! Run: cargo run -p extender-host-macos               (GUI, default 0.0.0.0:9000)
//!      cargo run -p extender-host-macos -- 0.0.0.0:9000  (headless)
//!      cargo run -p extender-host-macos -- --background  (GUI, window hidden: a sign-in start)
//! Requires Screen Recording + Accessibility permissions on first run.

mod awake;
mod background;
mod notify;
mod discovery;
mod gui;
mod host;
mod layout;
mod placement;
mod qr;
mod wifi;

use std::io;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use extender_protocol::{self as protocol, CaptureMode, ClientHello, ClientPlatform, Message};
use extender_transport::{self as transport, Conn, PinGuard};

const MAX_DIMENSION: u32 = 16384;

/// Lifecycle events from the accept loop — consumed by the GUI or the CLI logger.
pub(crate) enum HostEvent {
    Waiting,
    Connected { peer: String, platform: ClientPlatform },
    Disconnected(String),
    Error(String),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1) {
        Some(addr) if addr != "--gui" && addr != extender_host_ui::BACKGROUND_ARG => run_cli(&addr),
        _ => gui::run(),
    }
}

fn run_cli(addr: &str) -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(addr)?;
    println!(
        "extender-host-macos listening on {addr} (protocol v{})",
        protocol::PROTOCOL_VERSION
    );
    let stop = AtomicBool::new(false);
    let vdisplays = Arc::new(Mutex::new(host::VDisplays::default()));
    serve_loop(&listener, &stop, 0, &vdisplays, &extender_host_ui::Sessions::new(), &|event| match event {
        HostEvent::Waiting => println!("waiting for a client to connect..."),
        HostEvent::Connected { peer, platform } => {
            println!("client connected: {peer} ({platform:?})");
        }
        HostEvent::Disconnected(peer) => println!("client {peer} disconnected"),
        HostEvent::Error(msg) => eprintln!("{msg}"),
    });
    Ok(())
}

/// Accept and serve clients until `stop` is set. Non-blocking so the stop flag
/// is checked promptly between connections. A virtual display lasts as long as
/// the session that made it: it is removed when that device disconnects (see
/// `host::serve_session`). Each session is listed in `sessions` while it runs.
pub(crate) fn serve_loop(
    listener: &TcpListener,
    stop: &AtomicBool,
    expected_pin: u32,
    vdisplays: &Arc<Mutex<host::VDisplays>>,
    sessions: &extender_host_ui::Sessions,
    on_event: &(dyn Fn(HostEvent) + Sync),
) {
    // Every event also goes in the log file (host-ui's log.rs).
    extender_host_ui::log::start(env!("CARGO_PKG_VERSION"));
    let on_event = &|event: HostEvent| {
        match &event {
            HostEvent::Waiting => {}
            HostEvent::Connected { peer, platform } => {
                extender_host_ui::log::line(format_args!("{peer} connected ({platform:?})"));
            }
            HostEvent::Disconnected(peer) => {
                extender_host_ui::log::line(format_args!("{peer} disconnected, ready for the next one"));
            }
            HostEvent::Error(msg) => extender_host_ui::log::line(msg),
        }
        on_event(event);
    };
    let _ = listener.set_nonblocking(true);
    on_event(HostEvent::Waiting);
    // One wrong-PIN count for this whole loop: per host, not per address,
    // because the remote-access relay makes every peer look like the same one.
    let mut guard = PinGuard::new();
    // This host's long-term key and the devices that have paired with it. A
    // paired device reconnects with its key and no PIN — even after the PIN
    // changes — until "Paired devices ▸ Forget" (host-ui's pairing panel).
    let mut store = extender_host_ui::pairing_store();

    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, peer_addr)) => {
                let peer = peer_addr.to_string();
                // Locked after too many wrong PINs: close it before the
                // handshake, so no PIN is tested while the lock lasts.
                if let Some(refusal) = guard.refuse(Instant::now()) {
                    // A current client is told how long to wait; anything else
                    // is just closed. No code is tested either way.
                    transport::refuse_locked(stream, refusal.left);
                    if refusal.first {
                        on_event(HostEvent::Error(refusal.message(&peer)));
                    }
                    continue;
                }
                let _ = stream.set_nonblocking(false);
                // Until the hello is in, a peer has proved nothing: bound it, or
                // one silent connection holds this loop and nobody else gets in.
                transport::begin_handshake(&stream);
                // Transport encryption first: an encrypting native client opens with
                // the Noise preamble (run the responder handshake, keyed by the PIN);
                // a legacy/loopback plaintext peer (e.g. the WebSocket bridge) is
                // passed through untouched. Then the hello handshake runs inside it.
                let mut conn = match transport::accept_with(stream, expected_pin, &mut store, &peer_addr.ip().to_string()) {
                    Ok(conn) => conn,
                    Err(e) => {
                        if transport::is_pin_rejection(&e) {
                            guard.record_failure(Instant::now());
                        }
                        on_event(HostEvent::Error(format!("handshake with {peer} failed: {e}")));
                        on_event(HostEvent::Waiting);
                        if let Some(notice) = guard.notice(Instant::now()) {
                            on_event(HostEvent::Error(notice));
                        }
                        continue;
                    }
                };
                if !conn.is_encrypted() {
                    eprintln!(
                        "warning: client {peer} connected without transport encryption (plaintext)"
                    );
                }
                if conn.auth() == transport::PeerAuth::LegacyPin {
                    eprintln!(
                        "warning: client {peer} uses the v0.3 handshake, which lets a recording of it be \
                         brute-forced for the PIN — update that app"
                    );
                }
                if let Some((platform, mode, w, h, name, scale, version)) =
                    read_hello(&mut conn, &peer, expected_pin, &mut guard)
                {
                    let _ = conn.end_handshake();
                    extender_host_ui::name_paired_device(&mut store, conn.auth(), platform, &name);
                    // Identify this host so the client can label/icon the connection.
                    if let Ok(mut writer) = conn.try_clone() {
                        let _ = protocol::write_framed(
                            &mut writer,
                            &Message::HostInfo {
                                os: "macos".into(),
                                name: host_name(),
                            },
                        );
                    }
                    on_event(HostEvent::Connected { peer: peer.clone(), platform });
                    // Listed under "Connected now" (with Disconnect) until this
                    // block ends.
                    let _session = sessions.begin(&conn, &name, platform, &peer, mode);
                    // Hosting stopped while this one was still connecting.
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    // The display stays awake until the session ends (awake.rs).
                    let _awake = awake::Awake::hold();
                    let phone = matches!(platform, ClientPlatform::Ios | ClientPlatform::Android);
                    let result = match mode {
                        CaptureMode::ControlOnly => host::serve_control_only(conn, phone),
                        _ => host::serve_session(
                            conn,
                            mode,
                            w,
                            h,
                            scale,
                            &name,
                            vdisplays,
                            version,
                            phone,
                        ),
                    };
                    if let Err(e) = result {
                        on_event(HostEvent::Error(format!("session with {peer} ended: {e}")));
                    }
                    on_event(HostEvent::Disconnected(peer));
                }
                on_event(HostEvent::Waiting);
                if let Some(notice) = guard.notice(Instant::now()) {
                    on_event(HostEvent::Error(notice));
                }
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => on_event(HostEvent::Error(format!("accept failed: {e}"))),
        }
    }
}

fn read_hello(
    stream: &mut Conn,
    peer: &str,
    expected_pin: u32,
    guard: &mut PinGuard,
) -> Option<(ClientPlatform, CaptureMode, u32, u32, String, u16, u32)> {
    // `read_hello` also picks up the scaling a newer client appends (else 100%).
    let (hello, extras): (ClientHello, protocol::HelloExtras) = match protocol::read_hello(stream) {
        Ok(h) => h,
        Err(e) => {
            extender_host_ui::log::warn(format_args!("client {peer} sent no valid hello: {e}"));
            return None;
        }
    };
    if hello.protocol_version != protocol::PROTOCOL_VERSION {
        eprintln!(
            "warning: client {peer} protocol v{} != host v{} — proceeding anyway",
            hello.protocol_version,
            protocol::PROTOCOL_VERSION
        );
    }
    // A v2 peer settled this in the handshake: it proved the code (SPAKE2),
    // or it is a paired device, which does not send the current PIN at all.
    if expected_pin != 0 && !stream.auth().settles_pin() && hello.pin != expected_pin {
        extender_host_ui::log::warn(format_args!("client {peer} rejected: wrong pairing PIN"));
        // A plaintext peer never runs Noise, so this is where ITS guesses show
        // up. Count them too, or this would be the free way round the lockout.
        guard.record_failure(Instant::now());
        return None;
    }
    guard.record_success();
    if hello.width == 0
        || hello.height == 0
        || hello.width > MAX_DIMENSION
        || hello.height > MAX_DIMENSION
    {
        eprintln!(
            "client {peer} hello has implausible size {}x{}; skipping",
            hello.width, hello.height
        );
        return None;
    }
    // Label the virtual display by the device name the client supplied, falling
    // back to a generic platform label when it's empty.
    let display_name = if hello.device_name.trim().is_empty() {
        hello.platform.device_label().to_string()
    } else {
        hello.device_name.clone()
    };
    let scale = extras.scale();
    println!(
        "client {peer} hello: {}x{} at {scale}%, mode {:?}, platform {:?}, device {display_name:?}",
        hello.width, hello.height, hello.capture_mode, hello.platform
    );
    Some((
        hello.platform,
        hello.capture_mode,
        hello.width,
        hello.height,
        display_name,
        scale,
        hello.protocol_version,
    ))
}

/// This Mac's own name, as in System Settings ("Anna's MacBook Pro").
///
/// Not `hostname` unless there is nothing else: the network can rename that to
/// just "Mac", and two Macs of one name match each other's saved row on a phone.
pub(crate) fn host_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let ask = |command: &str, args: &[&str]| {
        std::process::Command::new(command)
            .args(args)
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    NAME.get_or_init(|| {
        ask("/usr/sbin/scutil", &["--get", "ComputerName"])
            .or_else(|| ask("hostname", &[]))
            .unwrap_or_else(|| "this Mac".to_owned())
    })
    .clone()
}
