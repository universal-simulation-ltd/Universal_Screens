//! Windows clicker host: accept a client, then inject its input events into the
//! local desktop via `SendInput`. Unlike the macOS host this captures and streams
//! *no* video — it's the true [`CaptureMode::ControlOnly`] implementation (M6c),
//! so a phone can drive PowerPoint / a PDF on this laptop with no Mac involved.
//!
//! Run: cargo run -p extender-host-windows [-- BIND_ADDR]   (default 0.0.0.0:9000)
//! Windows-only (uses Win32 `SendInput`); will not compile on other platforms.

mod awake;
mod background;
mod discovery;
mod firewall;
mod gui;
mod instance;
mod notify;
mod qr;
mod snapshot;
mod stream;
mod wifi;
mod winlist;

use std::io;
use std::mem::size_of;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use extender_protocol::{
    self as protocol, Button, CaptureMode, ClientHello, ClientPlatform, Input, Message,
};
use extender_transport::{self as transport, Conn, PinGuard};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_HWHEEL,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    MOUSE_EVENT_FLAGS,
    VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F10, VK_F11,
    VK_F12, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_HOME, VK_INSERT,
    VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_NEXT, VK_OEM_1, VK_OEM_2, VK_OEM_3,
    VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS,
    VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE, VK_TAB,
    VK_UP,
};

/// Slide-preview snapshots: longest side ≤ this many px, at this JPEG quality.
const SNAPSHOT_MAX_DIM: u32 = 1000;
const SNAPSHOT_QUALITY: u8 = 70;
/// Wait this long after a key before snapshotting, so the slide has redrawn.
const SNAPSHOT_DELAY: Duration = Duration::from_millis(350);
/// Pre-scan: per-page settle time, and a safety cap on the page count.
const SCAN_PAGE_DELAY: Duration = Duration::from_millis(250);
const SCAN_MAX_PAGES: u32 = 500;
/// Wait after raising a window before sending F5, so it's foreground first.
const FOCUS_SETTLE: Duration = Duration::from_millis(250);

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
    // Capture, the cursor and UI Automation's text-field rects must all be in
    // physical pixels, or a scaled screen (150%) puts the phone's zoom in the
    // wrong place. The GUI gets this from winit; nothing does it for us here.
    unsafe {
        use windows::Win32::UI::HiDpi::{
            SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let listener = TcpListener::bind(addr)?;
    println!(
        "extender-host-windows listening on {addr} (protocol v{}, clicker + screen mirror)",
        protocol::PROTOCOL_VERSION
    );
    let stop = AtomicBool::new(false);
    // The headless CLI doesn't pair (PIN 0 = accept any); the GUI host pairs.
    serve_loop(&listener, &stop, 0, &extender_host_ui::Sessions::new(), &|event| match event {
        HostEvent::Waiting => println!("waiting for a client to connect..."),
        HostEvent::Connected { peer, platform } => {
            println!("client connected: {peer} ({platform:?})");
        }
        HostEvent::Disconnected(peer) => println!("client {peer} disconnected"),
        HostEvent::Error(msg) => eprintln!("{msg}"),
    });
    Ok(())
}

/// Accept and serve clients until `stop` is set, reporting lifecycle via
/// `on_event`. Accept is non-blocking so `stop` is observed promptly between
/// clients (an in-progress session ends when that client disconnects).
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
                // Transport encryption first: an encrypting native client opens with
                // the Noise preamble (run the responder handshake, keyed by the PIN);
                // a legacy/loopback plaintext peer (e.g. the WebSocket bridge) is
                // passed through untouched. Then the hello handshake runs inside it.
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
                        if let Some((platform, mode, name, version)) =
                            read_hello(&mut conn, &peer, expected_pin, &mut guard)
                        {
                            let _ = conn.end_handshake();
                            extender_host_ui::name_paired_device(&mut store, conn.auth(), platform, &name);
                            on_event(HostEvent::Connected { peer: peer.clone(), platform });
                            // Listed under "Connected now" (with Disconnect) until
                            // this block ends.
                            let _session = sessions.begin(&conn, &name, platform, &peer, mode);
                            // Hosting stopped while this one was still connecting.
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            // The display stays awake until the session ends (awake.rs).
                            let _awake = awake::Awake::hold();
                            if let Err(e) = serve(conn, mode, version) {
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

/// Read and log the client's [`ClientHello`], tolerating a protocol-version skew
/// the same way the macOS host does. Returns the client's [`ClientPlatform`],
/// mode and name (its device name, or its platform's label when it sent none —
/// for the paired-devices list), or `None` (and logs) on a missing or garbled
/// hello so the caller skips this client. The advertised size is irrelevant
/// here — without capture there's no display geometry to size.
fn read_hello(
    stream: &mut Conn,
    peer: &str,
    expected_pin: u32,
    guard: &mut PinGuard,
) -> Option<(ClientPlatform, CaptureMode, String, u32)> {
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
    // Pairing: when the host has a PIN, reject a client that didn't present it.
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
    let name = if hello.device_name.trim().is_empty() {
        hello.platform.device_label().to_owned()
    } else {
        hello.device_name.clone()
    };
    println!(
        "client {peer} hello: {}x{}, mode {:?}, platform {:?}, device {name:?}",
        hello.width, hello.height, hello.capture_mode, hello.platform
    );
    Some((hello.platform, hello.capture_mode, name, hello.protocol_version))
}

/// A request to the snapshot thread (which owns the downstream writer).
enum SnapReq {
    /// A slide-changing key was injected (HID usage id); refresh the preview and
    /// advance the tracked page index accordingly.
    Key(u32),
    /// Pre-scan the open document into the slide cache for next-slide look-ahead.
    Scan,
    /// (Re)send the list of open windows.
    ListWindows,
    /// Bring the window with this handle to the foreground; if the bool is set,
    /// also start its slideshow (F5).
    FocusWindow(i64, bool),
}

/// Serve one client. We always identify ourselves, then branch on the requested
/// [`CaptureMode`]: `ControlOnly` is the clicker (input + slide previews), while
/// `MirrorPrimary`/`VirtualDisplay` mirror the screen (H.264) while still
/// injecting input (for remote control). Returns when the client disconnects.
///
/// `version` is the client's protocol version, which decides what else it may
/// be sent (where typing lands, a request for its keyboard).
fn serve(stream: Conn, mode: CaptureMode, version: u32) -> Result<(), Box<dyn std::error::Error>> {
    let _ = stream.set_nodelay(true); // disable Nagle — low latency for input

    // A second handle on the socket carries everything downstream; the worker
    // thread owns it so the input loop never blocks on capture/encode.
    let mut writer = stream.try_clone()?;
    // Identify ourselves first so the client can label/icon a saved connection.
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    let _ = protocol::write_framed(&mut writer, &Message::HostInfo { os: "windows".into(), name });

    if mode == CaptureMode::ControlOnly {
        serve_clicker(stream, writer)
    } else {
        // VirtualDisplay = extend (capture a secondary/virtual monitor); else mirror.
        serve_mirror(stream, writer, mode == CaptureMode::VirtualDisplay, version)
    }
}

/// Clicker: inject input, and drive slide previews / deck scan / window picker on
/// a dedicated thread.
fn serve_clicker(stream: Conn, writer: Conn) -> Result<(), Box<dyn std::error::Error>> {
    let (snap_tx, snap_rx) = mpsc::channel::<SnapReq>();
    let snap_thread = thread::spawn(move || snapshot_loop(writer, &snap_rx));

    let mut input = stream;
    while let Some(event) = extender_host_ui::log::next_input(&mut input) {
        // Control requests are handled by the snapshot thread, not injected.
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
        inject(event);
        if let Some(code) = nav_code {
            let _ = snap_tx.send(SnapReq::Key(code));
        }
    }

    drop(snap_tx); // unblock the snapshot thread so it exits
    let _ = snap_thread.join();
    Ok(())
}

/// Mirror / extend / remote control: stream the screen (H.264) on a worker thread
/// while the input loop injects mouse/keys. `extend` streams a secondary/virtual
/// monitor instead of the primary.
fn serve_mirror(
    stream: Conn,
    writer: Conn,
    extend: bool,
    version: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_worker = stop.clone();
    // Driving the real screen (not a second one), a phone is told where typing
    // lands and, once a click lands in a text field, to bring its keyboard up.
    // Each only to a client that can read it: an older one would lose its
    // picture on a message it doesn't know.
    let watcher = (!extend && protocol::sends_focus(version))
        .then(|| Arc::new(extender_focus_watch::Watcher::start()));
    let clicks = watcher.clone().filter(|_| protocol::sends_keyboard(version));
    // Where the streamed screen sits, so an absolute move (a tap on the phone)
    // puts the pointer there; the phone is told it may tap to click.
    let place: stream::Placement = Arc::default();
    let follows = protocol::sends_pointer_follows(version);
    let stream_thread = {
        let place = place.clone();
        thread::spawn(move || stream::run(writer, &stop_worker, extend, watcher, &place, follows))
    };

    let mut input = stream;
    while let Some(event) = extender_host_ui::log::next_input(&mut input) {
        let click_done = matches!(event, Input::MouseButton { button: Button::Left, pressed: false });
        if let Input::MouseMove { x, y } = event {
            if let Some(screen) = place.lock().ok().and_then(|s| *s) {
                let (px, py) = protocol::place_on_screen(screen, x, y);
                let _ = unsafe { SetCursorPos(px, py) };
            }
            continue;
        }
        inject(event);
        if let (true, Some(watch)) = (click_done, &clicks) {
            let mut at = POINT::default();
            if unsafe { GetCursorPos(&mut at) }.is_ok() {
                watch.clicked((f64::from(at.x), f64::from(at.y)));
            }
        }
    }

    stop.store(true, Ordering::Relaxed); // end the stream when the client goes
    let _ = stream_thread.join();
    Ok(())
}

/// Drive slide previews on a dedicated thread: the current slide (live capture) on
/// connect and after each slide-changing key, plus the next slide from the
/// pre-scan cache. A `Scan` request (re)builds that cache by paging through the
/// document. Owns the page index and the cache. Exits when the client disconnects
/// (a socket write fails) or the input loop drops the sender.
fn snapshot_loop(mut writer: Conn, rx: &Receiver<SnapReq>) {
    let mut cache: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    let mut idx: i32 = 0;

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
        if handle_req(&mut writer, &cache, &mut idx, &mut scan, &mut refresh, first).is_err() {
            return;
        }
        // Let the slide redraw / window come forward, coalescing a burst.
        thread::sleep(SNAPSHOT_DELAY);
        while let Ok(req) = rx.try_recv() {
            if handle_req(&mut writer, &cache, &mut idx, &mut scan, &mut refresh, req).is_err() {
                return;
            }
        }
        let result = if scan {
            scan_deck(&mut writer, &mut cache, &mut idx)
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
                // Once it's foreground, start its slideshow / presenter mode.
                thread::sleep(FOCUS_SETTLE);
                tap_vk(VK_F5);
            }
            *refresh = true; // the newly-focused window becomes the next preview
        }
    }
    Ok(())
}

/// Send the host's open windows so the client can offer a focus picker.
fn send_window_list(writer: &mut Conn) -> io::Result<()> {
    let windows = winlist::list_windows();
    println!("sent window list ({} windows)", windows.len());
    protocol::write_framed(writer, &Message::WindowList { windows })
}

/// Update the tracked page index from an injected key (HID usage), clamping to the
/// known page range so it self-heals at the document ends.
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
/// client clears those tiles). Only a socket write error returns `Err` (the client
/// is gone); a capture failure is logged and skipped.
fn send_previews(
    writer: &mut Conn,
    cache: &[(u32, u32, Vec<u8>)],
    idx: i32,
) -> io::Result<()> {
    if let Some((width, height, data)) =
        snapshot::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY)
    {
        let bytes = data.len();
        protocol::write_framed(writer, &Message::Snapshot { width, height, slot: 0, data })?;
        println!("sent current preview {width}x{height} ({bytes} B JPEG)");
    } else {
        eprintln!("screen capture failed; skipping current preview");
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

/// Pre-scan the open document into `cache`: jump to the first page, page to the end
/// capturing each page (stopping when a page repeats — i.e. PageDown did nothing),
/// then return to the start. Resets `idx` to 0 and sends the first page's preview.
/// The user must keep the document focused for the duration.
fn scan_deck(
    writer: &mut Conn,
    cache: &mut Vec<(u32, u32, Vec<u8>)>,
    idx: &mut i32,
) -> io::Result<()> {
    println!("scanning deck...");
    cache.clear();
    tap_vk(VK_HOME); // jump to the first page
    thread::sleep(SNAPSHOT_DELAY);

    if let Some(page) = snapshot::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY) {
        cache.push(page);
    }
    for _ in 1..SCAN_MAX_PAGES {
        tap_vk(VK_NEXT); // PageDown
        thread::sleep(SCAN_PAGE_DELAY);
        let Some(page) = snapshot::capture_primary_jpeg(SNAPSHOT_MAX_DIM, SNAPSHOT_QUALITY) else {
            break;
        };
        // A page identical to the previous one means PageDown did nothing: the end.
        if cache.last().is_some_and(|prev| prev.2 == page.2) {
            break;
        }
        cache.push(page);
    }

    tap_vk(VK_HOME); // back to the start
    thread::sleep(SNAPSHOT_DELAY);
    *idx = 0;
    println!("scanned {} pages", cache.len());
    send_previews(writer, cache, *idx)
}

/// Tap a virtual key (down then up) — used to drive the document during a scan.
fn tap_vk(vk: VIRTUAL_KEY) {
    send_key(vk, true);
    send_key(vk, false);
}

/// Inject one input event via `SendInput`. Keyboard and a best-effort mouse path
/// are handled; pointer-position events are ignored because, with no capture,
/// there's no display geometry to map normalized coordinates into.
fn inject(input: Input) {
    match input {
        Input::Key { code, pressed } => {
            if let Some(vk) = hid_to_windows_vk(code) {
                send_key(vk, pressed);
            }
        }
        Input::Text { text } => send_text(&text),
        Input::MouseButton { button, pressed } => {
            let flags = match (button, pressed) {
                (Button::Left, true) => MOUSEEVENTF_LEFTDOWN,
                (Button::Left, false) => MOUSEEVENTF_LEFTUP,
                (Button::Right, true) => MOUSEEVENTF_RIGHTDOWN,
                (Button::Right, false) => MOUSEEVENTF_RIGHTUP,
                (Button::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
                (Button::Middle, false) => MOUSEEVENTF_MIDDLEUP,
            };
            send_mouse(flags, 0);
        }
        Input::Scroll { dx, dy } => {
            // One wheel notch is WHEEL_DELTA (120) units; treat a line as a notch.
            if dy != 0.0 {
                send_mouse(MOUSEEVENTF_WHEEL, (dy * 120.0) as i32);
            }
            if dx != 0.0 {
                send_mouse(MOUSEEVENTF_HWHEEL, (dx * 120.0) as i32);
            }
        }
        // Relative motion (the trackpad) needs no geometry — inject it directly.
        Input::MouseMoveRelative { dx, dy } => send_mouse_move_relative(dx as i32, dy as i32),
        // Absolute pointer positioning needs the streamed screen's geometry:
        // `serve_mirror` places it; an input-only session has none, so it's
        // ignored here.
        Input::MouseMove { .. } | Input::Touch { .. } | Input::Gesture(_) => {}
        // Handled in serve() (control requests, not injectable events).
        Input::ScanDeck | Input::ListWindows | Input::FocusWindow { .. } | Input::PlaceDisplay { .. } => {}
    }
}

/// Send a single key down or up via `SendInput`, using the virtual-key code (the
/// system supplies the scan code). Extended keys (arrows, navigation cluster,
/// right-hand modifiers) carry `KEYEVENTF_EXTENDEDKEY` so apps see the real key
/// rather than its numpad twin.
fn send_key(vk: VIRTUAL_KEY, pressed: bool) {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if is_extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !pressed {
        flags |= KEYEVENTF_KEYUP;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// Type Unicode text by sending each UTF-16 code unit as a `KEYEVENTF_UNICODE`
/// key down + up. Surrogate pairs are emitted as two code units; Windows
/// reassembles them into the final character.
fn send_text(text: &str) {
    let mut inputs = Vec::new();
    for unit in text.encode_utf16() {
        for keyup in [false, true] {
            let mut flags = KEYEVENTF_UNICODE;
            if keyup {
                flags |= KEYEVENTF_KEYUP;
            }
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: unit,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
    }
    if !inputs.is_empty() {
        unsafe {
            SendInput(&inputs, size_of::<INPUT>() as i32);
        }
    }
}

/// Send one mouse event with the given flags and `mouse_data` (the wheel delta
/// for scroll events, otherwise 0). The pointer is left where it is (no movement
/// flag), so button/scroll events act at the current cursor position.
fn send_mouse(flags: MOUSE_EVENT_FLAGS, mouse_data: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// Move the cursor by a relative delta (the trackpad). `MOUSEEVENTF_MOVE` without
/// `ABSOLUTE` is a relative move, so no display geometry is needed.
fn send_mouse_move_relative(dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

/// Whether a virtual key is an "extended" key, which must carry
/// `KEYEVENTF_EXTENDEDKEY` for `SendInput` to deliver it as the intended key
/// (per the Win32 keyboard scan-code rules).
fn is_extended(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_RIGHT
            | VK_LEFT
            | VK_UP
            | VK_DOWN
            | VK_PRIOR
            | VK_NEXT
            | VK_HOME
            | VK_END
            | VK_INSERT
            | VK_DELETE
            | VK_RCONTROL
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
    )
}

/// Map a USB-HID keyboard usage id (the platform-neutral code carried on the
/// wire) to a Windows virtual-key code. Mirrors `hid_to_macos` in the macOS host
/// (`crates/host/src/main.rs`). Returns `None` for keys not yet mapped.
#[rustfmt::skip]
fn hid_to_windows_vk(usage: u32) -> Option<VIRTUAL_KEY> {
    let vk = match usage {
        // Letters a–z -> 'A'..'Z' (VK codes are the ASCII uppercase values).
        0x04..=0x1D => VIRTUAL_KEY(0x41 + (usage - 0x04) as u16),
        // Digits 1–9 -> '1'..'9'.
        0x1E..=0x26 => VIRTUAL_KEY(0x31 + (usage - 0x1E) as u16),
        // 0.
        0x27 => VIRTUAL_KEY(0x30),
        // Enter, Escape, Backspace, Tab, Space.
        0x28 => VK_RETURN, 0x29 => VK_ESCAPE, 0x2A => VK_BACK, 0x2B => VK_TAB, 0x2C => VK_SPACE,
        // Punctuation: - = [ ] \ ; ' ` , . /  and CapsLock (OEM virtual keys).
        0x2D => VK_OEM_MINUS, 0x2E => VK_OEM_PLUS, 0x2F => VK_OEM_4, 0x30 => VK_OEM_6,
        0x31 => VK_OEM_5, 0x33 => VK_OEM_1, 0x34 => VK_OEM_7, 0x35 => VK_OEM_3,
        0x36 => VK_OEM_COMMA, 0x37 => VK_OEM_PERIOD, 0x38 => VK_OEM_2, 0x39 => VK_CAPITAL,
        // Arrows: right, left, down, up.
        0x4F => VK_RIGHT, 0x50 => VK_LEFT, 0x51 => VK_DOWN, 0x52 => VK_UP,
        // Navigation: PageUp/PageDown (slide back/forward), Home, End, Insert, Delete(fwd).
        0x4B => VK_PRIOR, 0x4E => VK_NEXT, 0x4A => VK_HOME, 0x4D => VK_END,
        0x49 => VK_INSERT, 0x4C => VK_DELETE,
        // Function keys F1–F12.
        0x3A => VK_F1, 0x3B => VK_F2, 0x3C => VK_F3, 0x3D => VK_F4, 0x3E => VK_F5, 0x3F => VK_F6,
        0x40 => VK_F7, 0x41 => VK_F8, 0x42 => VK_F9, 0x43 => VK_F10, 0x44 => VK_F11, 0x45 => VK_F12,
        // Modifiers: L/R control, shift, alt, gui (Windows key).
        0xE0 => VK_LCONTROL, 0xE1 => VK_LSHIFT, 0xE2 => VK_LMENU, 0xE3 => VK_LWIN,
        0xE4 => VK_RCONTROL, 0xE5 => VK_RSHIFT, 0xE6 => VK_RMENU, 0xE7 => VK_RWIN,
        _ => return None,
    };
    Some(vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_map_to_ascii_uppercase_vks() {
        assert_eq!(hid_to_windows_vk(0x04), Some(VIRTUAL_KEY(0x41))); // a -> 'A'
        assert_eq!(hid_to_windows_vk(0x1D), Some(VIRTUAL_KEY(0x5A))); // z -> 'Z'
                                                                      // 'B' is the PowerPoint screen-blank key.
        assert_eq!(hid_to_windows_vk(0x05), Some(VIRTUAL_KEY(0x42)));
    }

    #[test]
    fn digits_map_to_ascii_number_vks() {
        assert_eq!(hid_to_windows_vk(0x1E), Some(VIRTUAL_KEY(0x31))); // 1
        assert_eq!(hid_to_windows_vk(0x26), Some(VIRTUAL_KEY(0x39))); // 9
        assert_eq!(hid_to_windows_vk(0x27), Some(VIRTUAL_KEY(0x30))); // 0
    }

    #[test]
    fn clicker_navigation_keys_map() {
        assert_eq!(hid_to_windows_vk(0x4B), Some(VK_PRIOR)); // PageUp -> previous
        assert_eq!(hid_to_windows_vk(0x4E), Some(VK_NEXT)); // PageDown -> next
        assert_eq!(hid_to_windows_vk(0x4A), Some(VK_HOME));
        assert_eq!(hid_to_windows_vk(0x4D), Some(VK_END));
        assert_eq!(hid_to_windows_vk(0x4F), Some(VK_RIGHT));
        assert_eq!(hid_to_windows_vk(0x50), Some(VK_LEFT));
        assert_eq!(hid_to_windows_vk(0x29), Some(VK_ESCAPE)); // end slideshow
    }

    #[test]
    fn function_keys_map() {
        assert_eq!(hid_to_windows_vk(0x3E), Some(VK_F5)); // start slideshow
        assert_eq!(hid_to_windows_vk(0x3A), Some(VK_F1));
        assert_eq!(hid_to_windows_vk(0x45), Some(VK_F12));
    }

    #[test]
    fn blank_keys_map() {
        // '.' (Keynote/Slides blank) and 'b'/'w' (PowerPoint black/white).
        assert_eq!(hid_to_windows_vk(0x37), Some(VK_OEM_PERIOD));
        assert_eq!(hid_to_windows_vk(0x05), Some(VIRTUAL_KEY(0x42))); // b
        assert_eq!(hid_to_windows_vk(0x1A), Some(VIRTUAL_KEY(0x57))); // w
    }

    #[test]
    fn modifiers_map() {
        assert_eq!(hid_to_windows_vk(0xE0), Some(VK_LCONTROL));
        assert_eq!(hid_to_windows_vk(0xE1), Some(VK_LSHIFT));
        assert_eq!(hid_to_windows_vk(0xE2), Some(VK_LMENU));
        assert_eq!(hid_to_windows_vk(0xE3), Some(VK_LWIN));
        assert_eq!(hid_to_windows_vk(0xE7), Some(VK_RWIN));
    }

    #[test]
    fn unmapped_usage_returns_none() {
        assert_eq!(hid_to_windows_vk(0x00), None);
        assert_eq!(hid_to_windows_vk(0xFFFF), None);
    }

    #[test]
    fn page_index_tracks_nav_keys_and_clamps_to_the_deck() {
        let mut idx = 0;
        apply_index(&mut idx, 0x4E, 5); // PageDown
        assert_eq!(idx, 1);
        apply_index(&mut idx, 0x4F, 5); // Right
        assert_eq!(idx, 2);
        apply_index(&mut idx, 0x4B, 5); // PageUp
        assert_eq!(idx, 1);
        apply_index(&mut idx, 0x4A, 5); // Home -> first
        assert_eq!(idx, 0);
        apply_index(&mut idx, 0x4B, 5); // PageUp at start clamps
        assert_eq!(idx, 0);
        apply_index(&mut idx, 0x4D, 5); // End -> last
        assert_eq!(idx, 4);
        apply_index(&mut idx, 0x4E, 5); // PageDown at end clamps
        assert_eq!(idx, 4);
    }

    #[test]
    fn page_index_ignores_non_nav_keys() {
        let mut idx = 3;
        apply_index(&mut idx, 0, 5); // Text / no-op code
        assert_eq!(idx, 3);
        apply_index(&mut idx, 0x04, 5); // a letter
        assert_eq!(idx, 3);
    }

    #[test]
    fn page_index_has_no_upper_clamp_before_a_scan() {
        // With no cached pages the upper bound is unknown, so it just tracks deltas.
        let mut idx = 0;
        apply_index(&mut idx, 0x4E, 0);
        apply_index(&mut idx, 0x4E, 0);
        assert_eq!(idx, 2);
        apply_index(&mut idx, 0x4B, 0);
        assert_eq!(idx, 1);
        apply_index(&mut idx, 0x4B, 0);
        apply_index(&mut idx, 0x4B, 0);
        assert_eq!(idx, 0); // never negative
    }

    #[test]
    fn arrows_and_nav_are_extended_but_letters_are_not() {
        assert!(is_extended(VK_RIGHT));
        assert!(is_extended(VK_NEXT));
        assert!(!is_extended(VIRTUAL_KEY(0x41))); // 'A'
        assert!(!is_extended(VK_F5));
    }
}
