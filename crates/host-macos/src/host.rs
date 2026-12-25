//! macOS capture, encode, and input-injection logic.
//! Adapted from `crates/host/src/main.rs`; split into library-style entry points
//! so the GUI can spawn sessions on a background thread.

use std::ffi::{c_char, CString};
use std::io::{BufWriter, Read, Write};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use apple_cf::dispatch_queue::dispatch_async_and_wait;
use apple_cf::iosurface::IOSurface;
use apple_cf::raw;
use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton, ScrollEventUnit,
};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGPoint;
use extender_protocol::{
    self as protocol, Button, CaptureMode, Codec as WireCodec, DisplaySide, Gesture, Input, Message,
    TouchPhase,
};
use extender_transport::Conn;
use screencapturekit::prelude::*;
use screencapturekit::stream::delegate_trait::StreamCallbacks;
use videotoolbox::prelude::*;

const FPS: i32 = 60;
const BITRATE: i32 = 40_000_000;

extern "C" {
    /// `width`/`height` are the display's size in points; with `hidpi` set it is
    /// backed by a framebuffer twice that in each direction (Retina).
    fn extender_vdisplay_create(width: u32, height: u32, name: *const c_char, hidpi: bool) -> u32;
    /// Release a virtual display so the window server removes it. Returns 1 if a
    /// display with that id was held, else 0.
    fn extender_vdisplay_destroy(id: u32) -> u32;
}

/// Global bounds of a display: origin x/y and width/height in points.
type Bounds = (f64, f64, f64, f64);

/// A live virtual display. It belongs to one session: `serve_session` removes
/// it when that session ends (until 2026-11-19 it was kept for the next
/// reconnect, which left the Mac with a display nobody could see).
#[derive(Clone)]
pub(crate) struct Display {
    pub(crate) id: u32,
    /// The pixel size the client asked for, which is what gets captured.
    pub(crate) size: (u32, u32),
    /// The client's scaling (100 = 1:1); above 100 the display is HiDPI at
    /// `size / scale` points, so things look as big as on the client.
    pub(crate) scale: u16,
    bounds: Bounds,
    /// The descriptor name the display was actually created with — i.e. the
    /// resolved label `resolved_name(friendly, device)`. A `CGVirtualDisplay`
    /// can't be renamed in place, so a differing name forces a recreate.
    pub(crate) name: String,
    /// The raw connecting-device name (e.g. "iPhone"), kept so the GUI can show
    /// the live "Friendly (Device)" label after a rename without nesting the
    /// brackets, and so a recreate re-resolves the label correctly.
    pub(crate) device_base: String,
}

/// The label a virtual display gets: the user's friendly name with the device in
/// brackets, e.g. "Screen (iPhone)"; or just the device name when no override.
pub(crate) fn resolved_name(friendly: Option<&str>, device: &str) -> String {
    match friendly {
        Some(f) if !f.trim().is_empty() => format!("{} ({})", f.trim(), device),
        _ => device.to_string(),
    }
}

/// Shared registry of virtual displays, so the GUI can list / rename / remove the
/// displays the server thread creates. There's at most one live virtual display
/// in the current single-session host, but this is a `Vec` so the list UI and a
/// future multi-display host need no reshaping.
#[derive(Default)]
pub(crate) struct VDisplays {
    /// Displays currently registered with the window server.
    pub(crate) entries: Vec<Display>,
    /// User-set friendly name. When present it overrides the connecting device's
    /// name on the next (re)create, so the display stops being relabelled per
    /// device and reads as whatever the user chose.
    pub(crate) friendly_name: Option<String>,
}

/// Remove (tear down) the virtual display with `id`, dropping it from the
/// registry. Safe to call from the GUI thread; the shim guards its own table. If
/// a session is actively streaming this display the stream will end — that's the
/// intended "remove it" behaviour.
pub(crate) fn remove_display(state: &Arc<Mutex<VDisplays>>, id: u32) {
    unsafe { extender_vdisplay_destroy(id) };
    let mut s = state.lock().unwrap();
    s.entries.retain(|d| d.id != id);
}

/// Set (or clear, with `None`) the user's friendly-name override. Applies on the
/// next connect / display (re)create; existing live displays keep their current
/// name until then.
pub(crate) fn set_friendly_name(state: &Arc<Mutex<VDisplays>>, name: Option<String>) {
    state.lock().unwrap().friendly_name = name.filter(|n| !n.trim().is_empty());
}

/// Serve a video/control session. Dispatches on `mode`: extend creates (or
/// reuses) a virtual display, mirror captures the primary, control-only streams
/// no video. A virtual display is removed when the session ends, however it
/// ends: a second screen that has gone away must not stay on the Mac, where
/// windows and the pointer can wander onto it and be lost (James, 2026-11-19).
pub(crate) fn serve_session(
    stream: Conn,
    mode: CaptureMode,
    target_w: u32,
    target_h: u32,
    scale: u16,
    name: &str,
    vdisplays: &Arc<Mutex<VDisplays>>,
    client_version: u32,
    phone: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = stream.set_nodelay(true);

    let (id, size, bounds) = match mode {
        CaptureMode::VirtualDisplay => ensure_display(vdisplays, target_w, target_h, scale, name)?,
        CaptureMode::MirrorPrimary | CaptureMode::ControlOnly => primary_display()?,
    };

    // Only a virtual display belongs to this device and can be moved by it.
    let device = (mode == CaptureMode::VirtualDisplay).then(|| name.to_owned());
    match mode {
        CaptureMode::ControlOnly => {
            receive_and_inject(stream, id, 1.0, None, None, phone);
            Ok(())
        }
        _ => {
            // Where typing lands, for a phone driving the real screen (its
            // keyboard covers half the picture). Not for a second screen:
            // nobody types into one from the phone.
            let mirror = mode == CaptureMode::MirrorPrimary;
            let focus = mirror && protocol::sends_focus(client_version);
            // And, once a click lands in a text field, ask for its keyboard.
            let keyboard = mirror && protocol::sends_keyboard(client_version);
            // A tap on the picture clicks where the finger is (v13): the phone
            // sends an absolute move first, which receive_and_inject places.
            let follows = mirror && protocol::sends_pointer_follows(client_version);
            let result = serve_video(stream, id, size, bounds, device, focus, keyboard, follows, phone);
            if mode == CaptureMode::VirtualDisplay {
                remove_display(vdisplays, id);
                println!("removed virtual display {id}: its device disconnected");
            }
            result
        }
    }
}

/// Put virtual display `id` on `side` of the main display and remember the side
/// for `device`. Called from the GUI and from a client's `Input::PlaceDisplay`.
pub(crate) fn place_display(id: u32, device: &str, side: DisplaySide) {
    match crate::placement::place(id, side) {
        Ok(()) => crate::placement::remember(device, side),
        Err(e) => eprintln!("could not place display {id} {}: {e}", side.as_str()),
    }
}

/// Where display `id` is right now. Read per input event rather than once, so
/// moving the display mid-session (GUI or client) never misplaces the pointer.
fn display_bounds(id: u32) -> Bounds {
    let b = CGDisplay::new(id).bounds();
    (b.origin.x, b.origin.y, b.size.width, b.size.height)
}

/// Control-only: inject the client's input into the real desktop, stream no video.
pub(crate) fn serve_control_only(
    stream: Conn,
    phone: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = stream.set_nodelay(true);
    let (id, _, _) = primary_display()?;
    receive_and_inject(stream, id, 1.0, None, None, phone);
    Ok(())
}

/// Capture + encode the target display and stream it to the client. A fresh
/// ScreenCaptureKit session and VideoToolbox encoder per client guarantees the
/// stream always opens on a keyframe.
fn serve_video(
    stream: Conn,
    target_id: u32,
    capture: (u32, u32),
    bounds: Bounds,
    device: Option<String>,
    focus: bool,
    keyboard: bool,
    follows: bool,
    phone: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = stream.set_nodelay(true);
    let content = SCShareableContent::get()?;
    let display = content
        .displays()
        .into_iter()
        .find(|d| d.display_id() == target_id)
        .ok_or(
            "target display not in shareable content \
             (is Screen Recording permission granted?)",
        )?;

    let (width, height) = capture;
    println!("capturing display {target_id} at {width}x{height} px");

    let encoder = Arc::new(
        CompressionSession::builder(width as i32, height as i32, Codec::H264)
            .with_real_time(true)
            .with_allow_frame_reordering(false)
            .with_average_bit_rate(BITRATE)
            .with_expected_frame_rate(f64::from(FPS))
            .with_max_keyframe_interval(FPS)
            .build()?,
    );

    let filter = SCContentFilter::create()
        .with_display(&display)
        .with_excluding_windows(&[])
        .build();
    let config = SCStreamConfiguration::new()
        .with_width(width)
        .with_height(height)
        .with_fps(FPS as u32);

    let (tx, rx) = mpsc::sync_channel::<EncodedFrame>(2);
    let frame_no = Arc::new(AtomicI64::new(0));

    // Set when the capture stops (e.g. the target virtual display was removed
    // from the GUI, or any SCStream error). Without this, no more frames arrive
    // and `stream_to_client` would block on `rx.recv()` forever — wedging the
    // accept loop so the next connection is never served.
    let dead = Arc::new(AtomicBool::new(false));
    let delegate = {
        let dead_err = dead.clone();
        let dead_stop = dead.clone();
        StreamCallbacks::new()
            .on_error(move |e| {
                extender_host_ui::log::warn(format_args!("SCStream error: {e}"));
                dead_err.store(true, Ordering::Relaxed);
            })
            .on_stop(move |e| {
                if let Some(msg) = e {
                    extender_host_ui::log::warn(format_args!("SCStream stopped: {msg}"));
                }
                dead_stop.store(true, Ordering::Relaxed);
            })
    };

    // Deliver capture callbacks on our own *serial* queue so teardown can drain
    // it. ScreenCaptureKit can run one more `did_output_sample_buffer` after
    // `stop_capture()` returns, but the handler closure (which owns `tx` and an
    // encoder handle) is freed when `sc` drops — a late callback would then
    // use-after-free the channel and segfault. Same fix as the CLI host (4da06f6).
    let capture_queue =
        DispatchQueue::new("uk.co.unisim.screens.capture", DispatchQoS::UserInteractive);

    let mut sc = SCStream::new_with_delegate(&filter, &config, delegate);
    {
        let encoder = encoder.clone();
        let frame_no = frame_no.clone();
        sc.add_output_handler_with_queue(
            move |sample: CMSampleBuffer, _ty: SCStreamOutputType| {
                capture_and_encode(&sample, &encoder, &frame_no, &tx);
            },
            SCStreamOutputType::Screen,
            Some(&capture_queue),
        );
    }

    let input_stream = stream.try_clone()?;
    // Kept only to shut the socket down once streaming stops, so the input
    // thread's blocking read returns even when the client vanished without
    // closing the connection (it would otherwise hold this session forever).
    let closer = stream.try_clone()?;
    // Set when the client stops sending: it hung up, or Disconnect in the
    // window shut the socket. ScreenCaptureKit sends no frames while a display
    // is idle, so on a second screen nobody is looking at no write ever fails;
    // without this the session (and its display) outlived the client.
    let gone = Arc::new(AtomicBool::new(false));
    // Remote control sends relative motion in stream pixels; convert to points.
    let rel_scale = bounds.2 / f64::from(width);
    let watcher = focus.then(|| Arc::new(extender_focus_watch::Watcher::start()));
    let input_thread = {
        let gone = gone.clone();
        // Clicks are watched for landing in a text field only for a client
        // that can be asked to open its keyboard.
        let clicks = watcher.clone().filter(|_| keyboard);
        thread::spawn(move || {
            receive_and_inject(input_stream, target_id, rel_scale, device, clicks, phone);
            gone.store(true, Ordering::Relaxed);
        })
    };

    sc.start_capture()?;
    let result = stream_to_client(stream, &rx, width, height, &dead, &gone, watcher.as_deref(), target_id, follows);
    end_capture(rx, &capture_queue, || {
        let _ = sc.stop_capture();
    });
    let _ = closer.shutdown(std::net::Shutdown::Both);
    let _ = input_thread.join();
    result
}

/// Stop the capture and wait until no sample callback can still be running.
///
/// `rx` goes first. The callback hands frames over with a blocking send on a
/// two-frame channel, so once nobody reads, it can be parked there on the
/// capture queue. The barrier below would then wait for it forever, and the
/// accept loop with it: the port still answered but no client was ever served
/// again until the app was restarted (2026-12-22). Dropping the receiver makes
/// that send, and any later one, return at once.
///
/// The barrier: an empty block on the serial capture queue can only run once
/// every already-queued callback has finished, so after this returns nothing
/// can touch the sender or the handler closure, and dropping the stream can't
/// be the use-after-free that crashed the host on disconnect.
fn end_capture<T>(rx: mpsc::Receiver<T>, queue: &DispatchQueue, stop: impl FnOnce()) {
    drop(rx);
    stop();
    dispatch_async_and_wait(queue, || {});
}

/// Read input events from the client and inject them until the client disconnects.
///
/// `rel_scale` converts the client's relative motion into points: 1.0 for the
/// trackpad (no video), and points-per-stream-pixel in a video session, where
/// Remote control sends its motion in the stream's pixels (a Retina capture has
/// two per point, so unscaled the pointer would run twice as far as the finger).
///
/// `device` is set for a virtual-display session: its client may then move the
/// display with [`Input::PlaceDisplay`]. `clicks`, when set, is told where each
/// left click lands, to see whether it puts the cursor in a text field. `phone`
/// says the client sends the letter it means, not the key pressed (layout.rs).
fn receive_and_inject(
    mut stream: Conn,
    id: u32,
    rel_scale: f64,
    device: Option<String>,
    clicks: Option<Arc<extender_focus_watch::Watcher>>,
    phone: bool,
) {
    if phone {
        crate::layout::refresh();
    }
    let mut cursor = current_cursor(display_bounds(id));
    // Track whether the left button is held so moves can be posted as drags —
    // Quartz only treats LeftMouseDragged (not MouseMoved) as a drag, so a
    // held-button move otherwise wouldn't select text / drag windows.
    let mut left_down = false;
    let mut held = Held { by_letter: phone, ..Held::default() };
    read_inputs(&mut stream, |input| {
        if let Input::PlaceDisplay { side } = input {
            if let Some(device) = &device {
                place_display(id, device, side);
                cursor = current_cursor(display_bounds(id));
            }
            return;
        }
        let click_done = matches!(
            input,
            Input::MouseButton { button: Button::Left, pressed: false }
                | Input::Touch { phase: TouchPhase::Ended, .. }
        );
        inject(input, display_bounds(id), rel_scale, &mut cursor, &mut left_down, &mut held);
        if let (true, Some(watch)) = (click_done, &clicks) {
            watch.clicked(cursor);
        }
    });
    // A phone that drops between a shortcut's press and release must not leave
    // Cmd down on the Mac.
    for code in std::mem::take(&mut held.keys) {
        post_key(code, false, &held);
    }
}

/// Hand each `Input` the client sends to `on_input` until the connection ends,
/// however it ends: a clean hang-up (EOF), a reset, Disconnect in the window
/// (the socket shut down), or TCP keepalive giving up on a client that vanished
/// without closing (`ETIMEDOUT`, see `transport::set_keepalive`). All of them
/// return here, and in a video session this returning is what tells the
/// session its client has gone, so its virtual display is removed.
///
/// Reads and decodes apart: a whole frame that isn't an `Input` this host knows
/// (a newer client's) is skipped, so only the connection ending ends the loop.
fn read_inputs(stream: &mut impl Read, mut on_input: impl FnMut(Input)) {
    loop {
        match protocol::read_frame(stream) {
            Ok(body) => {
                if let Ok(input) = protocol::decode_frame::<Input>(&body) {
                    on_input(input);
                }
            }
            Err(e) => {
                extender_host_ui::log::input_ended(&e);
                return;
            }
        }
    }
}

/// Where the real pointer is, if it's on this display, so relative motion carries
/// on from it rather than jumping to the display's top-left corner; else the
/// display's centre.
fn current_cursor(bounds: Bounds) -> (f64, f64) {
    let (x, y, w, h) = bounds;
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .ok()
        .and_then(|source| CGEvent::new(source).ok())
        .map(|event| event.location())
        .filter(|p| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h)
        .map_or((x + w / 2.0, y + h / 2.0), |p| (p.x, p.y))
}

fn inject(
    input: Input,
    bounds: Bounds,
    rel_scale: f64,
    cursor: &mut (f64, f64),
    left_down: &mut bool,
    held: &mut Held,
) {
    let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else {
        return;
    };
    // While the left button is held, a move is a drag, not a hover.
    let move_type = |down: bool| {
        if down { CGEventType::LeftMouseDragged } else { CGEventType::MouseMoved }
    };
    match input {
        Input::MouseMove { x, y } => {
            *cursor = normalized_to_global(bounds, x, y);
            post_mouse(source, move_type(*left_down), *cursor, CGMouseButton::Left);
        }
        Input::MouseMoveRelative { dx, dy } => {
            let (dx, dy) = (f64::from(dx) * rel_scale, f64::from(dy) * rel_scale);
            cursor.0 = (cursor.0 + dx).clamp(bounds.0, bounds.0 + bounds.2 - 1.0);
            cursor.1 = (cursor.1 + dy).clamp(bounds.1, bounds.1 + bounds.3 - 1.0);
            post_mouse(source, move_type(*left_down), *cursor, CGMouseButton::Left);
        }
        Input::MouseButton { button, pressed } => {
            if button == Button::Left {
                *left_down = pressed;
            }
            let (event_type, cg_button) = match (button, pressed) {
                (Button::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
                (Button::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
                (Button::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
                (Button::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
                (Button::Middle, true) => (CGEventType::OtherMouseDown, CGMouseButton::Center),
                (Button::Middle, false) => (CGEventType::OtherMouseUp, CGMouseButton::Center),
            };
            post_mouse(source, event_type, *cursor, cg_button);
        }
        Input::Scroll { dx, dy } => {
            let (vertical, horizontal) = (dy.round() as i32, dx.round() as i32);
            if let Ok(event) =
                CGEvent::new_scroll_event(source, ScrollEventUnit::LINE, 2, vertical, horizontal, 0)
            {
                event.post(CGEventTapLocation::HID);
            }
        }
        Input::Key { code, pressed } => {
            if held.note(code, pressed) && pressed && held.by_letter {
                crate::layout::refresh();
            }
            post_key(code, pressed, held);
        }
        Input::Touch { phase, x, y, .. } => {
            *cursor = normalized_to_global(bounds, x, y);
            let event_type = match phase {
                TouchPhase::Began => CGEventType::LeftMouseDown,
                TouchPhase::Moved => CGEventType::LeftMouseDragged,
                TouchPhase::Ended | TouchPhase::Cancelled => CGEventType::LeftMouseUp,
            };
            post_mouse(source, event_type, *cursor, CGMouseButton::Left);
        }
        Input::Gesture(Gesture::SecondaryClick { x, y }) => {
            *cursor = normalized_to_global(bounds, x, y);
            post_mouse(source, CGEventType::RightMouseDown, *cursor, CGMouseButton::Right);
            if let Ok(up_source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) {
                post_mouse(up_source, CGEventType::RightMouseUp, *cursor, CGMouseButton::Right);
            }
        }
        Input::Gesture(Gesture::Pinch { .. }) => {}
        Input::Text { text } => {
            if let Ok(event) = CGEvent::new_keyboard_event(source, 0, true) {
                event.set_string(&text);
                event.set_flags(held.applied_to(event.get_flags()));
                event.post(CGEventTapLocation::HID);
            }
            if let Ok(up_source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) {
                if let Ok(event) = CGEvent::new_keyboard_event(up_source, 0, false) {
                    event.set_string(&text);
                    event.set_flags(held.applied_to(event.get_flags()));
                    event.post(CGEventTapLocation::HID);
                }
            }
        }
        // Slide deck / window picker are Windows-clicker-host features.
        Input::ScanDeck | Input::ListWindows | Input::FocusWindow { .. } => {}
        // Handled in `receive_and_inject`, which knows the display and device.
        Input::PlaceDisplay { .. } => {}
    }
}

fn normalized_to_global(bounds: Bounds, x: f32, y: f32) -> (f64, f64) {
    (bounds.0 + f64::from(x) * bounds.2, bounds.1 + f64::from(y) * bounds.3)
}

fn post_mouse(
    source: CGEventSource,
    event_type: CGEventType,
    pos: (f64, f64),
    button: CGMouseButton,
) {
    if let Ok(event) =
        CGEvent::new_mouse_event(source, event_type, CGPoint::new(pos.0, pos.1), button)
    {
        event.post(CGEventTapLocation::HID);
    }
}

/// Get or create a virtual display of `(w, h)` pixels for the connecting
/// `device_name`. Reuses a live display that still matches (size + resolved
/// name); otherwise tears down the stale one(s) and creates fresh. The resolved
/// name is the user's friendly-name override when set, else the device name (a
/// `CGVirtualDisplay` can't be renamed in place, so a differing name forces a
/// recreate). Keeps the shared `VDisplays` registry in sync so the GUI list is
/// accurate.
pub(crate) fn ensure_display(
    state: &Arc<Mutex<VDisplays>>,
    w: u32,
    h: u32,
    scale: u16,
    device_name: &str,
) -> Result<(u32, (u32, u32), Bounds), Box<dyn std::error::Error>> {
    let desired_name = {
        let s = state.lock().unwrap();
        resolved_name(s.friendly_name.as_deref(), device_name)
    };

    // Reconcile against what the window server actually has, reuse a match, and
    // tear down any stale/mismatched displays — all under the lock, but the
    // (potentially slow) create happens after we release it.
    {
        let active = CGDisplay::active_displays().unwrap_or_default();
        let mut s = state.lock().unwrap();
        s.entries.retain(|d| active.contains(&d.id));
        if let Some(d) = s
            .entries
            .iter()
            .find(|d| d.size == (w, h) && d.scale == scale && d.name == desired_name)
            .cloned()
        {
            return Ok((d.id, d.size, d.bounds));
        }
        let stale: Vec<u32> = s.entries.iter().map(|d| d.id).collect();
        for id in stale {
            println!("recreating virtual display as \"{desired_name}\" ({w}x{h})");
            unsafe { extender_vdisplay_destroy(id) };
        }
        s.entries.clear();
    }

    let c_name = CString::new(desired_name.as_str()).unwrap_or_default();
    let ((pw, ph), hidpi) = display_points(w, h, scale);
    let id = unsafe { extender_vdisplay_create(pw, ph, c_name.as_ptr(), hidpi) };
    if id == 0 {
        return Err("CGVirtualDisplay rejected the requested size".into());
    }
    let mut bounds = wait_for_display(id)
        .ok_or("virtual display did not register with the window server")?;
    println!(
        "created virtual display {id}: \"{desired_name}\" {pw}x{ph} pt{}, captured at {w}x{h} px",
        if hidpi { " (HiDPI)" } else { "" }
    );
    // macOS puts a new display wherever it likes; put it back where this device
    // was last placed.
    if let Some(side) = crate::placement::saved(device_name) {
        if let Err(e) = crate::placement::place(id, side) {
            eprintln!("could not restore display {id} to the {}: {e}", side.as_str());
        }
        bounds = display_bounds(id);
    }
    let d = Display {
        id,
        size: (w, h),
        scale,
        bounds,
        name: desired_name,
        device_base: device_name.to_string(),
    };
    state.lock().unwrap().entries.push(d.clone());
    Ok((d.id, d.size, d.bounds))
}

/// The virtual display's size in points, and whether it is HiDPI, for a
/// client asking for `w`×`h` pixels at `scale` percent.
///
/// At 100% the display is `w`×`h` at 1:1, as it always was. Above that it is
/// HiDPI at `w`×`h` ÷ scale points (a 2880×1800 laptop at 150% → 1920×1200 pt,
/// a 3840×2400 framebuffer), and capture scales that down to the client's
/// 2880×1800: crisp, and everything as big as on the client's own screen.
/// docs/M4-hidpi-deferred.md recorded HiDPI not sticking on macOS 26.2; on
/// macOS 27 the mode is current straight away when the descriptor's maximum
/// pixel size is twice the mode (probed 2026-11-18).
fn display_points(w: u32, h: u32, scale: u16) -> ((u32, u32), bool) {
    if scale <= 100 {
        return ((w, h), false);
    }
    let shrink = |px: u32| ((u64::from(px) * 100 / u64::from(scale)) as u32).max(1) & !1;
    ((shrink(w), shrink(h)), true)
}

fn primary_display() -> Result<(u32, (u32, u32), Bounds), Box<dyn std::error::Error>> {
    let display = CGDisplay::main();
    let id = display.id;
    let b = display.bounds();
    let bounds = (b.origin.x, b.origin.y, b.size.width, b.size.height);
    let size = (
        u32::try_from(display.pixels_wide()).unwrap_or(0),
        u32::try_from(display.pixels_high()).unwrap_or(0),
    );
    if size.0 == 0 || size.1 == 0 {
        return Err("primary display reported a zero pixel size".into());
    }
    Ok((id, size, bounds))
}

fn wait_for_display(id: u32) -> Option<Bounds> {
    for _ in 0..50 {
        if CGDisplay::active_displays()
            .unwrap_or_default()
            .contains(&id)
        {
            let b = CGDisplay::new(id).bounds();
            return Some((b.origin.x, b.origin.y, b.size.width, b.size.height));
        }
        thread::sleep(std::time::Duration::from_millis(100));
    }
    None
}

fn stream_to_client(
    stream: Conn,
    rx: &std::sync::mpsc::Receiver<EncodedFrame>,
    width: u32,
    height: u32,
    dead: &AtomicBool,
    gone: &AtomicBool,
    focus: Option<&extender_focus_watch::Watcher>,
    target_id: u32,
    follows: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    // A client that vanished (Wi-Fi off, lid shut) never closes the socket, and
    // the session cleared its timeouts after the handshake. Video flows
    // continuously while anything changes, so a write stuck this long means
    // nobody is reading.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut out = BufWriter::new(stream);
    let mut started = false;
    let mut count = 0u64;
    let mut sent_focus: Option<Message> = None;

    loop {
        // Where typing lands, when it has moved: written here, by the one
        // writer, between frames (a second writer would interleave frames). A
        // still screen sends no frames, so this also runs on the timeout below.
        if let (true, Some(watch)) = (started, focus) {
            let now = Message::focus_on(watch.latest(), display_bounds(target_id));
            if sent_focus.as_ref() != Some(&now) {
                if let Err(e) = send(&mut out, &now) {
                    extender_host_ui::log::video_ended(&e);
                    return Ok(());
                }
                sent_focus = Some(now);
            }
            if watch.take_keyboard_request() {
                if let Err(e) = send(&mut out, &Message::OpenKeyboard) {
                    extender_host_ui::log::video_ended(&e);
                    return Ok(());
                }
            }
        }
        // Poll rather than block forever: if the capture stops (display removed /
        // SCStream error) no more frames arrive, so we watch `dead` and return so
        // the session ends and the accept loop is free to serve the next client.
        // A quarter second, so a moved cursor reaches a still screen's phone soon.
        let frame = match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => {
                if dead.load(Ordering::Relaxed) || gone.load(Ordering::Relaxed) {
                    return Ok(());
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if gone.load(Ordering::Relaxed) {
            return Ok(());
        }
        if frame.data.is_empty() {
            continue;
        }
        let keyframe = protocol::is_keyframe(WireCodec::H264, &frame.data);

        if !started {
            if !keyframe {
                continue;
            }
            let parameter_sets =
                h264_parameter_sets(&frame).ok_or("could not extract SPS/PPS from encoder")?;
            let start =
                Message::StreamStart { width, height, codec: WireCodec::H264, parameter_sets };
            let mut opened = protocol::write_framed(&mut out, &start);
            if follows {
                opened = opened.and_then(|()| protocol::write_framed(&mut out, &Message::PointerFollowsTaps));
            }
            if let Err(e) = opened {
                extender_host_ui::log::video_ended(&e);
                return Ok(());
            }
            started = true;
            println!("stream started: {width}x{height} H.264");
        }

        let (pts_value, pts_timescale) = frame.presentation_time;
        let msg = Message::Frame { pts_value, pts_timescale, keyframe, data: frame.data };
        if let Err(e) = send(&mut out, &msg) {
            extender_host_ui::log::video_ended(&e);
            return Ok(());
        }

        count += 1;
        if count.is_multiple_of(120) {
            println!("streamed {count} frames");
        }
    }
}

/// Write one message and push it out at once.
fn send(out: &mut BufWriter<Conn>, msg: &Message) -> std::io::Result<()> {
    protocol::write_framed(out, msg)?;
    out.flush()
}

fn capture_and_encode(
    sample: &CMSampleBuffer,
    encoder: &CompressionSession,
    frame_no: &AtomicI64,
    tx: &SyncSender<EncodedFrame>,
) {
    let Some(pixel_buffer) = sample.image_buffer() else { return };
    let surface = unsafe {
        let raw_surface = raw::CVPixelBufferGetIOSurface(pixel_buffer.as_ptr() as _);
        if raw_surface.is_null() {
            return;
        }
        raw::CFRetain(raw_surface as _);
        IOSurface::from_ptr(raw_surface as _)
    };

    let pts = frame_no.fetch_add(1, Ordering::Relaxed);
    match encoder.encode(&surface, (pts, FPS)) {
        Ok(frame) => {
            let _ = tx.send(frame);
        }
        Err(e) => eprintln!("encode failed: {e}"),
    }
}

fn h264_parameter_sets(frame: &EncodedFrame) -> Option<Vec<Vec<u8>>> {
    let format = frame.cm_sample_buffer()?.format_description()?;
    let desc = format.as_ptr();

    let mut count: usize = 0;
    let status = unsafe {
        raw::CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
            desc as _,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut count,
            ptr::null_mut(),
        )
    };
    if status != 0 || count == 0 {
        return None;
    }

    let mut sets = Vec::with_capacity(count);
    for index in 0..count {
        let mut data: *const u8 = ptr::null();
        let mut size: usize = 0;
        let status = unsafe {
            raw::CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                desc as _,
                index,
                &mut data,
                &mut size,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status != 0 || data.is_null() {
            return None;
        }
        sets.push(unsafe { std::slice::from_raw_parts(data, size) }.to_vec());
    }
    Some(sets)
}

#[rustfmt::skip]
fn hid_to_macos(usage: u32) -> Option<u16> {
    let keycode: u16 = match usage {
        0x04 => 0x00, 0x05 => 0x0B, 0x06 => 0x08, 0x07 => 0x02, 0x08 => 0x0E, 0x09 => 0x03,
        0x0A => 0x05, 0x0B => 0x04, 0x0C => 0x22, 0x0D => 0x26, 0x0E => 0x28, 0x0F => 0x25,
        0x10 => 0x2E, 0x11 => 0x2D, 0x12 => 0x1F, 0x13 => 0x23, 0x14 => 0x0C, 0x15 => 0x0F,
        0x16 => 0x01, 0x17 => 0x11, 0x18 => 0x20, 0x19 => 0x09, 0x1A => 0x0D, 0x1B => 0x07,
        0x1C => 0x10, 0x1D => 0x06,
        0x1E => 0x12, 0x1F => 0x13, 0x20 => 0x14, 0x21 => 0x15, 0x22 => 0x17, 0x23 => 0x16,
        0x24 => 0x1A, 0x25 => 0x1C, 0x26 => 0x19, 0x27 => 0x1D,
        0x28 => 0x24, 0x29 => 0x35, 0x2A => 0x33, 0x2B => 0x30, 0x2C => 0x31,
        0x2D => 0x1B, 0x2E => 0x18, 0x2F => 0x21, 0x30 => 0x1E, 0x31 => 0x2A, 0x33 => 0x29,
        0x34 => 0x27, 0x35 => 0x32, 0x36 => 0x2B, 0x37 => 0x2F, 0x38 => 0x2C, 0x39 => 0x39,
        0x4F => 0x7C, 0x50 => 0x7B, 0x51 => 0x7D, 0x52 => 0x7E,
        0x4B => 0x74, 0x4E => 0x79, 0x4A => 0x73, 0x4D => 0x77, 0x49 => 0x72, 0x4C => 0x75,
        0x3A => 0x7A, 0x3B => 0x78, 0x3C => 0x63, 0x3D => 0x76, 0x3E => 0x60, 0x3F => 0x61,
        0x40 => 0x62, 0x41 => 0x64, 0x42 => 0x65, 0x43 => 0x6D, 0x44 => 0x67, 0x45 => 0x6F,
        0xE0 => 0x3B, 0xE1 => 0x38, 0xE2 => 0x3A, 0xE3 => 0x37,
        0xE4 => 0x3E, 0xE5 => 0x3C, 0xE6 => 0x3D, 0xE7 => 0x36,
        _ => return None,
    };
    Some(keycode)
}

#[cfg(test)]
mod display_points_tests {
    use super::display_points;

    #[test]
    fn one_hundred_percent_is_one_to_one() {
        assert_eq!(display_points(2880, 1800, 100), ((2880, 1800), false));
    }

    #[test]
    fn scaling_gives_a_hidpi_display_that_looks_like_the_client() {
        assert_eq!(display_points(2880, 1800, 150), ((1920, 1200), true));
        assert_eq!(display_points(2880, 1800, 200), ((1440, 900), true));
        // Odd results are rounded down to even, which video encoders want.
        assert_eq!(display_points(1366, 768, 125), ((1092, 614), true));
    }
}

#[cfg(test)]
mod session_end_tests {
    use super::read_inputs;
    use extender_protocol::{self as protocol, Input};
    use std::io::{self, Read};
    use std::net::{TcpListener, TcpStream};
    use std::time::{Duration, Instant};

    /// Gives `bytes`, then fails every read with `error` — what a blocked
    /// `recv` returns once TCP keepalive gives up on a peer (`ETIMEDOUT`).
    struct ThenFail {
        bytes: io::Cursor<Vec<u8>>,
        error: io::ErrorKind,
    }

    impl Read for ThenFail {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.bytes.read(buf)? {
                0 => Err(self.error.into()),
                n => Ok(n),
            }
        }
    }

    fn framed(input: &Input) -> Vec<u8> {
        let mut out = Vec::new();
        protocol::write_framed(&mut out, input).unwrap();
        out
    }

    #[test]
    fn a_keepalive_timeout_ends_the_session_like_a_hang_up() {
        let wire = framed(&Input::MouseMove { x: 0.25, y: 0.75 });
        let mut stream = ThenFail { bytes: io::Cursor::new(wire.clone()), error: io::ErrorKind::TimedOut };
        let mut got = 0;
        read_inputs(&mut stream, |_| got += 1);
        assert_eq!(got, 1, "the input before the failure is still delivered");

        // A clean hang-up (EOF) ends it the same way.
        let mut eof = io::Cursor::new(wire);
        let mut got = 0;
        read_inputs(&mut eof, |_| got += 1);
        assert_eq!(got, 1);
    }

    #[test]
    fn a_reset_also_ends_it() {
        let mut stream = ThenFail { bytes: io::Cursor::new(Vec::new()), error: io::ErrorKind::ConnectionReset };
        read_inputs(&mut stream, |_| panic!("no input was sent"));
    }

    /// Over a real socket whose peer stays connected but says nothing: the
    /// read's failure (a read timeout standing in for keepalive's, which takes
    /// 40 s and needs the peer's packets to stop arriving) returns control, so
    /// the session's teardown runs.
    #[test]
    fn a_silent_peer_whose_read_fails_returns_control() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _peer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut host, _) = listener.accept().unwrap();
        extender_transport::set_keepalive(&host).unwrap();
        host.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let started = Instant::now();
        read_inputs(&mut host, |_| panic!("no input was sent"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}

/// The modifier keys (HID usages) this session's client is holding down.
///
/// Quartz fills a new event's modifier flags in from the keyboard's state at that
/// moment, which lags behind keys posted just before it. A phone sends Cmd, C and
/// Cmd up back to back, so the C could go out as a plain "c", or the letter after
/// it as another Cmd shortcut. The session keeps its own account and stamps it on
/// every key.
#[derive(Default)]
struct Held {
    keys: Vec<u32>,
    /// A phone's keys are the letters it means (layout.rs).
    by_letter: bool,
}

impl Held {
    fn flag(code: u32) -> Option<CGEventFlags> {
        Some(match code {
            0xE0 | 0xE4 => CGEventFlags::CGEventFlagControl,
            0xE1 | 0xE5 => CGEventFlags::CGEventFlagShift,
            0xE2 | 0xE6 => CGEventFlags::CGEventFlagAlternate,
            0xE3 | 0xE7 => CGEventFlags::CGEventFlagCommand,
            _ => return None,
        })
    }

    /// Whether `code` is a modifier.
    fn note(&mut self, code: u32, pressed: bool) -> bool {
        let modifier = Self::flag(code).is_some();
        if modifier {
            self.keys.retain(|c| *c != code);
            if pressed {
                self.keys.push(code);
            }
        }
        modifier
    }

    fn has(&self, flag: CGEventFlags) -> bool {
        self.keys.iter().any(|code| Self::flag(*code) == Some(flag))
    }

    /// The Mac key for `code`, with these modifiers held.
    fn keycode(&self, code: u32) -> Option<u16> {
        self.by_letter
            .then(|| {
                let shift = self.has(CGEventFlags::CGEventFlagShift);
                crate::layout::key_for(code, self.has(CGEventFlags::CGEventFlagCommand), shift)
            })
            .flatten()
            .or_else(|| hid_to_macos(code))
    }

    /// `flags` with the four modifiers as held here, and the rest (an arrow's Fn
    /// and keypad flags, Caps Lock) left alone.
    fn applied_to(&self, mut flags: CGEventFlags) -> CGEventFlags {
        for code in 0xE0..=0xE3 {
            flags.remove(Self::flag(code).unwrap());
        }
        for code in &self.keys {
            flags.insert(Self::flag(*code).unwrap());
        }
        flags
    }
}

fn post_key(code: u32, pressed: bool, held: &Held) {
    let Some(keycode) = held.keycode(code) else { return };
    let Ok(source) = CGEventSource::new(CGEventSourceStateID::HIDSystemState) else { return };
    if let Ok(event) = CGEvent::new_keyboard_event(source, keycode, pressed) {
        event.set_flags(held.applied_to(event.get_flags()));
        event.post(CGEventTapLocation::HID);
    }
}

#[cfg(test)]
mod key_row_tests {
    use super::{hid_to_macos, CGEventFlags, Held};

    #[test]
    fn a_held_modifier_is_on_every_key_until_it_is_let_go() {
        let (cmd, shift) = (CGEventFlags::CGEventFlagCommand, CGEventFlags::CGEventFlagShift);
        let arrow = CGEventFlags::CGEventFlagNumericPad | CGEventFlags::CGEventFlagSecondaryFn;
        let mut held = Held::default();
        held.note(0xE3, true);
        held.note(0xE1, true);
        held.note(0x50, true); // an arrow is not a modifier
        assert_eq!(held.applied_to(arrow), arrow | cmd | shift);
        held.note(0xE3, false);
        // Quartz still says Cmd: the session knows better.
        assert_eq!(held.applied_to(cmd), shift);
        held.note(0xE1, false);
        assert_eq!(held.applied_to(cmd | shift), CGEventFlags::empty());
    }

    /// Every key in the phones' Remote control key row, against Carbon's
    /// `kVK_*` codes (HIToolbox/Events.h).
    #[test]
    fn the_phones_key_row_reaches_the_right_mac_keys() {
        for (hid, mac) in [
            (0x29, 0x35), // Esc
            (0x2B, 0x30), // Tab
            (0x50, 0x7B), // left
            (0x51, 0x7D), // down
            (0x52, 0x7E), // up
            (0x4F, 0x7C), // right
            (0x4C, 0x75), // forward delete
            (0x4A, 0x73), // Home
            (0x4D, 0x77), // End
            (0x4B, 0x74), // Page Up
            (0x4E, 0x79), // Page Down
        ] {
            assert_eq!(hid_to_macos(hid), Some(mac), "HID {hid:#x}");
        }
    }
}

#[cfg(test)]
mod end_capture_tests {
    use super::*;
    use apple_cf::dispatch_queue::dispatch_async;

    /// A client that goes away while frames are flowing leaves the capture
    /// callback blocked on a full channel. Ending the capture must still return.
    #[test]
    fn a_callback_blocked_on_a_full_channel_does_not_hang_the_session() {
        let queue = DispatchQueue::new("test.end-capture", DispatchQoS::UserInteractive);
        let (tx, rx) = mpsc::sync_channel::<u8>(2);
        let (full, is_full) = mpsc::channel();
        dispatch_async(&queue, move || {
            tx.send(1).unwrap();
            tx.send(2).unwrap();
            full.send(()).unwrap();
            let _ = tx.send(3);
        });
        is_full.recv_timeout(Duration::from_secs(5)).unwrap();
        thread::sleep(Duration::from_millis(100));

        let (done, finished) = mpsc::channel();
        thread::spawn(move || {
            end_capture(rx, &queue, || {});
            let _ = done.send(());
        });
        assert!(finished.recv_timeout(Duration::from_secs(5)).is_ok(), "end_capture hung");
    }
}
