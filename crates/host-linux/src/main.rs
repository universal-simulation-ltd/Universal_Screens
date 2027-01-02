//! Linux clicker host: accept a client, then inject its input events into the
//! local desktop through the kernel's **uinput** device (see [`inject`]).
//!
//! A phone can drive PowerPoint, LibreOffice Impress or a PDF on this machine,
//! see live slide previews of it, and pick which window the keys land in — and,
//! on an X11 session, watch the screen itself: [`stream`] mirrors it as H.264
//! (Stage 2b of `docs/LINUX-HOST.md`), or becomes a **second screen** —
//! [`vdisplay`] grows the X framebuffer and declares the new area a RandR
//! monitor, so the phone is extra desktop rather than a copy of this one.
//!
//! ⚠️ **Previews, the mirror and the window picker are X11 only** — Stage 2 of
//! `docs/LINUX-HOST.md`. Injection (uinput) is one implementation that works
//! under X11 and every Wayland compositor alike; capture is not, and Wayland's
//! is a different job again (portal + PipeWire, Stage 3). On Wayland both
//! degrade rather than fail: [`capture`] reports why, and [`winlist`] returns an
//! empty list because Wayland has no window-enumeration protocol at all.
//!
//! Run: `extender-host-linux [BIND_ADDR]` (default `0.0.0.0:9000`), or with no
//! argument for the GUI host window.
//!
//! Linux-only (uses uinput); will not compile on other platforms.

mod awake;
mod background;
mod capture;
mod discovery;
mod firewall;
mod gui;
mod inject;
mod layout;
mod qr;
/// The H.264 mirror (Stage 2b) — X11 capture into openh264, wired in `serve`.
mod stream;
/// The X11 **second screen** — a RandR monitor over a grown root framebuffer,
/// so the phone becomes an extra display rather than a copy of this one.
mod vdisplay;
mod wifi;
mod winlist;
/// Live-X-server tests; see the module docs for how to run them and for why a
/// skip is made loud rather than silent.
#[cfg(test)]
mod x11_tests;

use std::io;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use extender_protocol::{
    self as protocol, Button, CaptureMode, ClientHello, ClientPlatform, Input, Message,
};
use extender_transport::{self as transport, Conn, PinGuard};

use crate::inject::Injector;

/// Slide previews: the same cap and quality the Windows and macOS hosts use, so
/// a phone gets an identically sized tile whichever host it is driving.
const SNAPSHOT_MAX_DIM: u32 = 1000;
const SNAPSHOT_QUALITY: u8 = 70;
/// Wait this long after a key before capturing, so the slide has redrawn.
const SNAPSHOT_DELAY: Duration = Duration::from_millis(350);
/// Pre-scan: per-page settle time, and a safety cap on the page count.
const SCAN_PAGE_DELAY: Duration = Duration::from_millis(250);
const SCAN_MAX_PAGES: u32 = 500;
/// Wait after raising a window before sending F5, so it is focused first.
const FOCUS_SETTLE: Duration = Duration::from_millis(250);
/// Largest client panel size this host will believe, matching the macOS host.
/// The hello's size is what a second screen is built from, so a nonsense value
/// would be a nonsense `xrandr` framebuffer rather than merely a bad log line.
const MAX_DIMENSION: u32 = 16384;

/// HID usage ids for the keys the deck scan taps. The clicker's own key handling
/// is the client's job; these are the two this host originates.
const HID_HOME: u32 = 0x4A;
const HID_PAGE_DOWN: u32 = 0x4E;
const HID_F5: u32 = 0x3E;

/// A request from the input loop to the snapshot thread. Identical in shape to
/// the Windows host's, because it answers the same three protocol messages.
enum SnapReq {
    /// A slide-changing key was injected (HID usage id); refresh the preview and
    /// move the tracked page index accordingly.
    Key(u32),
    /// Pre-scan the open document into the slide cache for next-slide look-ahead.
    Scan,
    /// (Re)send the window list.
    ListWindows,
    /// Raise a window, optionally starting its slideshow once it is focused.
    FocusWindow(i64, bool),
}

/// The injector, shared because the snapshot thread originates keystrokes of its
/// own (the deck scan's Home/PageDown, and F5 after raising a window) while the
/// input loop is injecting the client's.
type SharedInjector = Arc<Mutex<Option<Injector>>>;

/// A lifecycle event from the accept loop, for the CLI logger or the GUI window.
pub(crate) enum HostEvent {
    /// Listening and idle (no client).
    Waiting,
    /// A client connected: its address and the device platform from its hello.
    Connected { peer: String, platform: ClientPlatform },
    /// The client disconnected (its address).
    Disconnected(String),
    /// A non-fatal accept error.
    Error(String),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // An explicit bind address (used by scripts) runs headless on the console;
    // no argument launches the GUI host window.
    match std::env::args().nth(1) {
        Some(addr) if addr != "--gui" && addr != extender_host_ui::BACKGROUND_ARG => run_cli(&addr),
        _ => gui::run(),
    }
}

/// Headless console host: bind, then serve clients forever, logging to stdout.
fn run_cli(addr: &str) -> Result<(), Box<dyn std::error::Error>> {
    // Fail loudly and early rather than accepting a client and then dropping
    // every keystroke on the floor — the failure mode this check exists for.
    if let Some(problem) = inject::uinput_status().problem() {
        eprintln!("warning: {problem}");
        eprintln!("         the host will still accept clients, but nothing will be injected.");
    }

    let listener = TcpListener::bind(addr)?;
    println!(
        "universal-screens linux host listening on {} (protocol v{})",
        listener.local_addr()?,
        protocol::PROTOCOL_VERSION
    );
    let stop = AtomicBool::new(false);
    serve_loop(&listener, &stop, 0, &extender_host_ui::Sessions::new(), &|event| match event {
        HostEvent::Waiting => println!("waiting for a client…"),
        HostEvent::Connected { peer, platform } => println!("client {peer} connected ({platform:?})"),
        HostEvent::Disconnected(peer) => println!("client {peer} disconnected"),
        HostEvent::Error(msg) => eprintln!("{msg}"),
    });
    Ok(())
}

/// Accept and serve clients until `stop` is set. Identical in shape to the
/// Windows and macOS hosts: Noise first (keyed by the pairing PIN), then the
/// plaintext-inside-the-tunnel hello, then the session. Each session is listed
/// in `sessions` while it runs.
pub(crate) fn serve_loop(
    listener: &TcpListener,
    stop: &AtomicBool,
    expected_pin: u32,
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
                let _ = stream.set_nonblocking(false); // blocking reads for the session
                // Until the hello is in, a peer has proved nothing: bound it, or
                // one silent connection holds this loop and nobody else gets in.
                transport::begin_handshake(&stream);
                match transport::accept_with(stream, expected_pin, &mut store, &peer_addr.ip().to_string()) {
                    Ok(mut conn) => {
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
                        if let Some(req) = read_hello(&mut conn, &peer, expected_pin, &mut guard) {
                            let _ = conn.end_handshake();
                            extender_host_ui::name_paired_device(&mut store, conn.auth(), req.platform, &req.label);
                            on_event(HostEvent::Connected {
                                peer: peer.clone(),
                                platform: req.platform,
                            });
                            // Listed under "Connected now" (with Disconnect)
                            // until this block ends.
                            let _session = sessions.begin(&conn, &req.label, req.platform, &peer, req.mode);
                            // Hosting stopped while this one was still connecting.
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            // The display stays awake until the session ends (awake.rs).
                            let _awake = awake::Awake::hold();
                            if let Err(e) = serve(conn, &req) {
                                on_event(HostEvent::Error(format!("session with {peer} ended: {e}")));
                            }
                            on_event(HostEvent::Disconnected(peer));
                        }
                    }
                    Err(e) => {
                        if transport::is_pin_rejection(&e) {
                            guard.record_failure(Instant::now());
                        }
                        on_event(HostEvent::Error(format!("handshake with {peer} failed: {e}")));
                    }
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

/// The half of a client's [`ClientHello`] this host acts on.
///
/// A struct rather than the macOS host's five-tuple, which reads
/// `Some((platform, mode, width, height, name))` at both ends and has two `u32`s
/// next to each other that nothing but their order distinguishes.
struct ClientRequest {
    platform: ClientPlatform,
    mode: CaptureMode,
    /// The client's panel size in physical pixels, used to size a second screen.
    size: (u32, u32),
    /// The device's name, already defaulted from the platform when the client
    /// sent none.
    label: String,
    /// The client's protocol version, which decides what else it may be sent
    /// (where typing lands, a request for its keyboard).
    version: u32,
}

/// Read and log the client's [`ClientHello`], tolerating a protocol-version skew
/// the way the other hosts do. Returns what this host needs from it, or `None`
/// (and logs) on a missing, garbled or implausible hello.
fn read_hello(
    stream: &mut Conn,
    peer: &str,
    expected_pin: u32,
    guard: &mut PinGuard,
) -> Option<ClientRequest> {
    let hello: ClientHello = match protocol::read_framed(stream) {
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
    // ⚠️ Checked, not trusted: the size decides how far this host grows the X
    // framebuffer for a second screen. The same bound the macOS host applies.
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
    // Label a second screen by the name the client supplied, falling back to a
    // generic platform label when it sent none.
    let label = if hello.device_name.trim().is_empty() {
        hello.platform.device_label().to_owned()
    } else {
        hello.device_name.clone()
    };
    println!(
        "client {peer} hello: {}x{}, mode {:?}, platform {:?}, device {label:?}",
        hello.width, hello.height, hello.capture_mode, hello.platform
    );
    Some(ClientRequest {
        platform: hello.platform,
        mode: hello.capture_mode,
        size: (hello.width, hello.height),
        label,
        version: hello.protocol_version,
    })
}

/// Serve one client until it disconnects: the clicker for
/// [`CaptureMode::ControlOnly`], otherwise the H.264 mirror.
///
/// WARNING: **a mode this host can't do is served as something else, not
/// refused.** The protocol's own note on [`CaptureMode::ControlOnly`] says a
/// host that can't do a mode may fall back - and the client has already drawn
/// its mode picker by the time it connects. Rejecting the session gives the user
/// a dead app and no reason.
///
/// Two requests still take a fall-back, and they are different:
///
/// - **A mirror with no X server** (a Wayland session without XWayland, or a
///   headless machine). There is nothing to photograph, so the mirror is
///   impossible rather than merely absent; the client is served as a clicker,
///   which is a working remote control with no video. Wayland capture is Stage 3
///   of `docs/LINUX-HOST.md`.
/// - **A second screen this X server cannot make.** [`vdisplay`] extends the
///   desktop by growing the root framebuffer, which a fixed-size headless server
///   (Xvfb) and a driver at its maximum both refuse. Its fall-back is a
///   *mirror*, not a clicker: the phone still shows the desktop, it just shows
///   the same one the monitor does. [`stream::run`] logs the reason.
fn serve(stream: Conn, req: &ClientRequest) -> Result<(), Box<dyn std::error::Error>> {
    let _ = stream.set_nodelay(true); // disable Nagle - low latency for input

    let mut writer = stream.try_clone()?;
    let name = host_name();
    let _ = protocol::write_framed(&mut writer, &Message::HostInfo { os: "linux".into(), name });
    // A phone sends the letter it means, not the key pressed (layout.rs).
    let phone = matches!(req.platform, ClientPlatform::Ios | ClientPlatform::Android);

    if req.mode == CaptureMode::ControlOnly {
        return serve_clicker(stream, writer, phone);
    }
    let mode = req.mode;
    match capture::status() {
        Ok(backend) => {
            let second_screen = mode == CaptureMode::VirtualDisplay;
            println!(
                "serving {mode:?} as {} ({backend})",
                if second_screen { "a second screen" } else { "a mirror" }
            );
            serve_mirror(
                stream,
                writer,
                &stream::StreamRequest {
                    second_screen,
                    client_size: req.size,
                    label: req.label.clone(),
                },
                req.version,
                phone,
            )
        }
        Err(reason) => {
            eprintln!(
                "client asked for {mode:?}, but {reason} - serving as a clicker instead \
                 (see docs/LINUX-HOST.md)"
            );
            serve_clicker(stream, writer, phone)
        }
    }
}

/// Mirror / remote control: stream the screen as H.264 on a worker thread while
/// this thread injects the client's input.
///
/// WARNING: no slide previews here, matching the Windows host. A mirror already
/// shows the slide, at 30 fps, so a second and slower picture of the same screen
/// would be redundant traffic - and the deck scan's page-turn storm would be
/// visible in the mirror as the desktop flickering through the whole deck.
fn serve_mirror(
    stream: Conn,
    writer: Conn,
    req: &stream::StreamRequest,
    version: u32,
    phone: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let injector = open_injector(phone);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_worker = Arc::clone(&stop);
    let req = req.clone();
    // Driving the real screen (not a second one), a phone is told where typing
    // lands and, once a click lands in a text field, to bring its keyboard up.
    // Each only to a client that can read it: an older one would lose its
    // picture on a message it doesn't know.
    let watcher = (!req.second_screen && protocol::sends_focus(version))
        .then(|| Arc::new(extender_focus_watch::Watcher::start()));
    let clicks = watcher.clone().filter(|_| protocol::sends_keyboard(version));
    // Where the streamed area sits, so an absolute move (a tap on the phone)
    // puts the pointer there; the phone is told it may tap to click.
    let place: stream::Placement = Arc::default();
    let follows = protocol::sends_pointer_follows(version);
    let stream_thread = {
        let place = Arc::clone(&place);
        thread::spawn(move || stream::run(writer, &stop_worker, &req, watcher, &place, follows))
    };

    let mut input = stream;
    while let Some(event) = extender_host_ui::log::next_input(&mut input) {
        let click_done = matches!(event, Input::MouseButton { button: Button::Left, pressed: false });
        if let Input::MouseMove { x, y } = event {
            if let Some(screen) = place.lock().ok().and_then(|s| *s) {
                let (px, py) = protocol::place_on_screen(screen, x, y);
                capture::warp_pointer(px, py);
            }
            continue;
        }
        if let Ok(mut guard) = injector.lock() {
            if let Some(i) = guard.as_mut() {
                i.inject(event);
            }
        }
        if let (true, Some(watch)) = (click_done, &clicks) {
            if let Some(at) = capture::pointer() {
                watch.clicked(at);
            }
        }
    }

    stop.store(true, Ordering::Relaxed); // end the stream when the client goes
    let _ = stream_thread.join();
    Ok(())
}

/// Open the uinput injector for one session, or report why it could not be
/// opened and carry on without one.
///
/// Reported **once per session rather than per keystroke**, and the session is
/// kept alive either way: the client shows "connected" and the GUI's uinput
/// warning is what explains why nothing moves. A session that died here instead
/// would look to the user like a network fault.
fn open_injector(phone: bool) -> SharedInjector {
    Arc::new(Mutex::new(match Injector::new(phone) {
        Ok(i) => Some(i),
        Err(e) => {
            eprintln!("cannot open uinput ({e}) - input will not be injected");
            None
        }
    }))
}

/// Clicker: inject input, and drive slide previews, the deck scan and the window
/// picker on a dedicated thread.
///
/// WARNING: the capture runs on its own thread for the same reason the Windows
/// twin's does. A grab plus a JPEG encode is tens of milliseconds, and doing it
/// inline would stall the next keystroke behind the preview of the last one -
/// and a clicker's whole value is that the key lands instantly.
fn serve_clicker(stream: Conn, writer: Conn, phone: bool) -> Result<(), Box<dyn std::error::Error>> {
    let injector = open_injector(phone);

    let (snap_tx, snap_rx) = mpsc::channel::<SnapReq>();
    let snap_injector = Arc::clone(&injector);
    let snap_thread = thread::spawn(move || snapshot_loop(writer, &snap_rx, &snap_injector));

    let mut input = stream;
    while let Some(event) = extender_host_ui::log::next_input(&mut input) {
        // Control requests are answered by the snapshot thread, not injected.
        match event {
            Input::ScanDeck => {
                let _ = snap_tx.send(SnapReq::Scan);
                continue;
            }
            Input::ListWindows => {
                let _ = snap_tx.send(SnapReq::ListWindows);
                continue;
            }
            Input::FocusWindow { id, start_show } => {
                let _ = snap_tx.send(SnapReq::FocusWindow(id, start_show));
                continue;
            }
            _ => {}
        }
        // A key press or committed text can change the slide; refresh the preview
        // after injecting it (Text reports code 0 = no page-index change).
        let nav_code = match &event {
            Input::Key { code, pressed: true } => Some(*code),
            Input::Text { .. } => Some(0),
            _ => None,
        };
        if let Ok(mut guard) = injector.lock() {
            if let Some(i) = guard.as_mut() {
                i.inject(event);
            }
        }
        if let Some(code) = nav_code {
            let _ = snap_tx.send(SnapReq::Key(code));
        }
    }

    drop(snap_tx); // unblock the snapshot thread so it exits
    let _ = snap_thread.join();

    if let Ok(guard) = injector.lock() {
        if let Some(dropped) = guard.as_ref().map(Injector::dropped_chars).filter(|&d| d > 0) {
            eprintln!(
                "note: {dropped} character(s) from the phone's keyboard could not be typed \
                 (no key for them here - see Injector::text in inject.rs)"
            );
        }
    }
    Ok(())
}

/// Press and release one key by HID usage id, from the snapshot thread.
fn tap(injector: &SharedInjector, hid: u32) {
    let Ok(mut guard) = injector.lock() else { return };
    let Some(i) = guard.as_mut() else { return };
    i.inject(Input::Key { code: hid, pressed: true });
    i.inject(Input::Key { code: hid, pressed: false });
}

/// Drive slide previews on a dedicated thread: the current slide (a live capture)
/// on connect and after each slide-changing key, plus the adjacent slides from
/// the pre-scan cache. Owns the page index and the cache. Exits when the client
/// disconnects (a socket write fails) or the input loop drops the sender.
fn snapshot_loop(mut writer: Conn, rx: &Receiver<SnapReq>, injector: &SharedInjector) {
    let mut cache: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    let mut idx: i32 = 0;

    // Say once, up front, which capture path this machine got - or why it got
    // none. Same reasoning as the uinput check: a silent no-preview session is
    // indistinguishable from a broken one.
    match capture::status() {
        Ok(backend) => println!("slide previews: {backend}"),
        Err(reason) => eprintln!("slide previews unavailable: {reason}"),
    }

    if send_previews(&mut writer, &cache, idx).is_err() {
        return; // client already gone
    }
    if send_window_list(&mut writer).is_err() {
        return;
    }
    loop {
        let Ok(first) = rx.recv() else { return };
        let mut scan = false;
        let mut refresh = false;
        if handle_req(&mut writer, injector, &cache, &mut idx, &mut scan, &mut refresh, first)
            .is_err()
        {
            return;
        }
        // Let the slide redraw / the window come forward, coalescing a burst of
        // keys into a single capture.
        thread::sleep(SNAPSHOT_DELAY);
        while let Ok(req) = rx.try_recv() {
            if handle_req(&mut writer, injector, &cache, &mut idx, &mut scan, &mut refresh, req)
                .is_err()
            {
                return;
            }
        }
        let result = if scan {
            scan_deck(&mut writer, injector, &mut cache, &mut idx)
        } else if refresh {
            send_previews(&mut writer, &cache, idx)
        } else {
            Ok(())
        };
        if result.is_err() {
            return;
        }
    }
}

/// Apply one snapshot-thread request: window list/focus act immediately, while
/// Key/Scan set flags so the loop coalesces a burst into a single capture.
fn handle_req(
    writer: &mut Conn,
    injector: &SharedInjector,
    cache: &[(u32, u32, Vec<u8>)],
    idx: &mut i32,
    scan: &mut bool,
    refresh: &mut bool,
    req: SnapReq,
) -> io::Result<()> {
    match req {
        SnapReq::Scan => *scan = true,
        SnapReq::Key(code) => {
            apply_index(idx, code, cache.len());
            *refresh = true;
        }
        SnapReq::ListWindows => send_window_list(writer)?,
        SnapReq::FocusWindow(id, start_show) => {
            winlist::focus_window(id);
            if start_show {
                // Once it is focused, start its slideshow / presenter mode.
                thread::sleep(FOCUS_SETTLE);
                tap(injector, HID_F5);
            }
            *refresh = true; // the newly-focused window becomes the next preview
        }
    }
    Ok(())
}

/// Send the host's open windows so the client can offer a focus picker.
///
/// WARNING: an empty list is sent rather than nothing at all. The client waits
/// for a `WindowList` before drawing the picker, so silence is an apparent hang;
/// empty renders as "no windows" and the user moves on. That is the permanent
/// answer on Wayland, which has no window-enumeration protocol - see [`winlist`].
fn send_window_list(writer: &mut Conn) -> io::Result<()> {
    let windows = winlist::list_windows();
    println!("sent window list ({} windows)", windows.len());
    protocol::write_framed(writer, &Message::WindowList { windows })
}

/// Update the tracked page index from an injected key (HID usage), clamping to
/// the known page range so it self-heals at the document ends.
fn apply_index(idx: &mut i32, code: u32, pages: usize) {
    match code {
        0x4E | 0x4F | 0x51 => *idx += 1, // PageDown / Right / Down
        0x4B | 0x50 | 0x52 => *idx -= 1, // PageUp / Left / Up
        0x4A => *idx = 0,                // Home
        0x4D => *idx = pages as i32 - 1, // End
        _ => {}                          // Text or other: stay put
    }
    let last = pages as i32 - 1;
    *idx = (*idx).max(0);
    if last >= 0 {
        *idx = (*idx).min(last);
    }
}

/// Send the current slide (a fresh live capture, slot 0) plus the previous and
/// next slides (from the pre-scan `cache`, slots -1 / +1, or empty markers so the
/// client clears those tiles). Only a socket write error returns `Err` (the
/// client is gone); a capture failure is logged and skipped.
fn send_previews(writer: &mut Conn, cache: &[(u32, u32, Vec<u8>)], idx: i32) -> io::Result<()> {
    if let Some((width, height, data)) =
        capture::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY)
    {
        let bytes = data.len();
        protocol::write_framed(writer, &Message::Snapshot { width, height, slot: 0, data })?;
        println!("sent current preview {width}x{height} ({bytes} B JPEG)");
    }
    // Adjacent slides from the cache, or empty markers so the client clears them.
    for (slot, offset) in [(-1, -1i32), (1, 1i32)] {
        let cached = usize::try_from(idx + offset).ok().and_then(|i| cache.get(i));
        let msg = match cached {
            Some((w, h, jpeg)) => {
                Message::Snapshot { width: *w, height: *h, slot, data: jpeg.clone() }
            }
            None => Message::Snapshot { width: 0, height: 0, slot, data: Vec::new() },
        };
        protocol::write_framed(writer, &msg)?;
    }
    Ok(())
}

/// Pre-scan the open document into `cache`: jump to the first page, page to the
/// end capturing each page (stopping when a page repeats - i.e. PageDown did
/// nothing), then return to the start. Resets `idx` to 0 and sends the first
/// page's preview. The user must keep the document focused throughout.
fn scan_deck(
    writer: &mut Conn,
    injector: &SharedInjector,
    cache: &mut Vec<(u32, u32, Vec<u8>)>,
    idx: &mut i32,
) -> io::Result<()> {
    // WARNING: without capture there are no pages to cache, and an unguarded
    // scan would spend two minutes tapping PageDown 500 times through the user's
    // live document to build nothing. This is the Wayland path.
    if !capture::is_available() {
        println!("deck scan skipped: no screen capture on this session");
        *idx = 0;
        cache.clear();
        return send_previews(writer, cache, *idx);
    }
    println!("scanning deck...");
    cache.clear();
    tap(injector, HID_HOME);
    thread::sleep(SNAPSHOT_DELAY);

    if let Some(page) = capture::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY) {
        cache.push(page);
    }
    for _ in 1..SCAN_MAX_PAGES {
        tap(injector, HID_PAGE_DOWN);
        thread::sleep(SCAN_PAGE_DELAY);
        let Some(page) = capture::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY) else {
            break;
        };
        // A page identical to the previous one means PageDown did nothing: the end.
        if cache.last().is_some_and(|prev| prev.2 == page.2) {
            break;
        }
        cache.push(page);
    }

    tap(injector, HID_HOME); // back to the start
    thread::sleep(SNAPSHOT_DELAY);
    *idx = 0;
    println!("scanned {} pages", cache.len());
    send_previews(writer, cache, *idx)
}

/// This machine's name, for the client's saved-connection label. `HOSTNAME` is a
/// shell variable rather than an exported one on many systems, so the kernel's
/// value is read directly first.
pub(crate) fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_owned())
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| "this PC".to_owned())
}
