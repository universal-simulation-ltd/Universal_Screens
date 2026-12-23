//! JNI bridge for the Android app: thin glue over [`extender_core::Session`] so
//! Kotlin can connect, pull encoded frames, and push input. The companion to the
//! C ABI in `extender-mobile-ffi` (which iOS uses); both wrap the same core.
//!
//! Frames are surfaced **Annex-B** so they feed `MediaCodec` directly: a `Start`
//! event (kind 0) carries the parameter sets as codec-specific data, each `Frame`
//! event (kind 1) carries that frame's NAL units. The event model is stateful to
//! keep the JNI surface small: [`nativeNextEvent`] advances to the next event and
//! returns its kind (or -1 at end of stream), then the `nativeEvent*` accessors
//! read the current event's fields.
//!
//! The Kotlin side is `com.universalsim.extender.ExtenderNative` — its package +
//! class name are encoded in every exported symbol below, so keep them in sync.

use std::cell::Cell;
use std::sync::mpsc::{self, Sender};

use extender_core::protocol::{self, Button, CaptureMode, Gesture, Input, TouchPhase};
use extender_core::{
    connect_problem, forget_host, paired_hosts, set_pairing_location, ClientHello, Codec, ConnectProblem,
    PairingLocation, Session, StreamEvent,
};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jbyteArray, jfloat, jint, jlong, jstring};
use jni::JNIEnv;

thread_local! {
    /// Why this thread's last `nativeConnect` failed: (problem code, seconds to
    /// wait), or (0, 0) after a success. Per thread, so two overlapping connect
    /// attempts (a cancel then a retry) never read each other's answer — the
    /// Kotlin side reads it on the same thread straight after the connect.
    static LAST_PROBLEM: Cell<(i32, u32)> = const { Cell::new((0, 0)) };
}

fn set_last_problem(problem: Option<ConnectProblem>) {
    LAST_PROBLEM.with(|p| p.set(problem.map_or((0, 0), |p| (p.code(), p.seconds()))));
}

/// Behind the `jlong` handle Kotlin holds: the session, the input sender, and the
/// "current" event most recently fetched by [`nativeNextEvent`].
struct AndroidSession {
    session: Session,
    input_tx: Sender<Input>,
    kind: i32,
    width: i32,
    height: i32,
    codec: i32,
    keyframe: bool,
    pts_value: i64,
    data: Vec<u8>,
}

/// Borrow the session behind a handle, or `None` if the handle is 0/null.
unsafe fn session<'a>(handle: jlong) -> Option<&'a mut AndroidSession> {
    unsafe { (handle as *mut AndroidSession).as_mut() }
}

fn codec_tag(codec: Codec) -> i32 {
    match codec {
        Codec::H264 => 0,
        Codec::Hevc => 1,
    }
}

fn send_input(handle: jlong, input: Input) {
    if let Some(s) = unsafe { session(handle) } {
        let _ = s.input_tx.send(input);
    }
}

// ---- pairing ---------------------------------------------------------------

/// Keep the pairing keys (this phone's long-term key and the hosts it has
/// paired with) in `dir` — the app's `filesDir`. ⚠️ Android has no default the
/// Rust side can find, so without this call a paired host still needs its code
/// every time.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSetPairingDir<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    dir: JString<'local>,
) {
    if let Ok(dir) = env.get_string(&dir) {
        let dir: String = dir.into();
        if !dir.is_empty() {
            set_pairing_location(PairingLocation::Dir(dir.into()));
        }
    }
}

/// The addresses of the computers this phone is paired with, one per line
/// (empty when none). A saved row offers "Forget this computer" only when its
/// address is on the list.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativePairedHosts<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    env.new_string(paired_hosts().join("\n")).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// "Forget this computer": drop the pairing with the host at `addr`, so the
/// next connection to it needs its code. Returns whether anything was
/// forgotten; false also when the pairing file could not be written.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeForgetHost<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    addr: JString<'local>,
) -> jboolean {
    let Ok(addr) = env.get_string(&addr) else { return 0 };
    let addr: String = addr.into();
    u8::from(forget_host(&addr).unwrap_or(false))
}

// ---- session lifecycle ---------------------------------------------------

/// Connect and return a handle (0 on failure; then `nativeLastConnectProblem`
/// says why). `capture_mode`: 0 = virtual
/// second screen, 1 = mirror the host's primary display, 2 = control-only
/// (input only, no video — the clicker). `pin` is the host's 4-digit pairing
/// code (0 = none).
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeConnect<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    addr: JString<'local>,
    width: jint,
    height: jint,
    capture_mode: jint,
    pin: jint,
    device_name: JString<'local>,
) -> jlong {
    let Ok(addr) = env.get_string(&addr) else {
        set_last_problem(Some(ConnectProblem::Other));
        return 0;
    };
    let addr: String = addr.into();
    // Optional human-readable device name (e.g. "James's phone"); labels the screen
    // this phone adds on the host. Empty string → host falls back to a platform label.
    let device_name: String = env.get_string(&device_name).map(Into::into).unwrap_or_default();
    let hello = ClientHello {
        protocol_version: protocol::PROTOCOL_VERSION,
        width: width as u32,
        height: height as u32,
        capture_mode: match capture_mode {
            1 => CaptureMode::MirrorPrimary,
            2 => CaptureMode::ControlOnly,
            _ => CaptureMode::VirtualDisplay,
        },
        platform: protocol::ClientPlatform::current(),
        pin: pin as u32,
        device_name,
    };
    let (input_tx, input_rx) = mpsc::channel();
    let result = Session::connect(&addr, &hello, input_rx);
    set_last_problem(result.as_ref().err().map(connect_problem));
    match result {
        Ok(session) => Box::into_raw(Box::new(AndroidSession {
            session,
            input_tx,
            kind: -1,
            width: 0,
            height: 0,
            codec: 0,
            keyframe: false,
            pts_value: 0,
            data: Vec::new(),
        })) as jlong,
        Err(_) => 0,
    }
}

/// Why the last `nativeConnect` ON THIS THREAD returned 0: a
/// `ConnectProblem` code (1 = other, 2 = bad address, 3 = unreachable, 4 = no
/// answer, 5 = dropped, 6 = wrong code, 7 = host locked, 8 = needs the code,
/// 9 = unknown host, 10 = older host, 11 = unsupported), or 0 after a success.
/// The app turns it into a sentence in the reader's language; no Rust error
/// text crosses to the UI.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeLastConnectProblem(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    LAST_PROBLEM.with(|p| p.get().0)
}

/// For problem 7 (host locked): seconds until the host takes another code.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeLastConnectWaitSeconds(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    LAST_PROBLEM.with(|p| i32::try_from(p.get().1).unwrap_or(i32::MAX))
}

/// Disconnect and free the session.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeFree(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        drop(unsafe { Box::from_raw(handle as *mut AndroidSession) });
    }
}

// ---- downstream events ---------------------------------------------------

/// Advance to the next event, storing it on the handle; returns its kind
/// (0 = Start, 1 = Frame, 2 = Snapshot, 3 = HostInfo, 4 = WindowList,
/// 5 = Focus, 6 = OpenKeyboard, 7 = PointerFollowsTaps) or -1 once the stream
/// ends. The Kotlin pump treats a kind it doesn't know as the end of the stream,
/// so the two change together. Call from one thread. For Focus the bytes are
/// four little-endian u16s, x y w h, all zero = not known; for HostInfo UTF-8
/// "os\nname"; for WindowList they are one "id\ttitle" line per window.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeNextEvent(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jint {
    let Some(s) = (unsafe { session(handle) }) else {
        return -1;
    };
    match s.session.next_event() {
        Some(StreamEvent::Start { width, height, codec, parameter_sets }) => {
            s.kind = 0;
            s.width = width as i32;
            s.height = height as i32;
            s.codec = codec_tag(codec);
            s.keyframe = false;
            s.pts_value = 0;
            s.data = protocol::annex_b_parameter_sets(&parameter_sets);
            0
        }
        Some(StreamEvent::Frame { pts_value, keyframe, data, .. }) => {
            s.kind = 1;
            s.keyframe = keyframe;
            s.pts_value = pts_value;
            let mut annex_b = Vec::new();
            protocol::append_annex_b(&mut annex_b, &data);
            s.data = annex_b;
            1
        }
        Some(StreamEvent::Snapshot { width, height, slot, data }) => {
            // A still slide preview: `data` is JPEG, surfaced as-is (no Annex-B).
            // The codec field carries `slot` (0 = current, -1 = previous, +1 = next).
            s.kind = 2;
            s.width = width as i32;
            s.height = height as i32;
            s.codec = slot;
            s.keyframe = false;
            s.pts_value = 0;
            s.data = data;
            2
        }
        Some(StreamEvent::HostInfo { os, name }) => {
            // Pack identity into the byte payload as UTF-8 "os\nname" so Kotlin can
            // read it via the existing nativeEventData accessor.
            s.kind = 3;
            s.data = format!("{os}\n{name}").into_bytes();
            3
        }
        Some(StreamEvent::WindowList { windows }) => {
            // Pack as one "id\ttitle" line per window for the Kotlin side to parse.
            s.kind = 4;
            let lines: Vec<String> =
                windows.iter().map(|(id, title)| format!("{id}\t{title}")).collect();
            s.data = lines.join("\n").into_bytes();
            4
        }
        Some(StreamEvent::Focus { x, y, w, h }) => {
            // Where typing lands, for the phone to keep in sight over its keyboard.
            s.kind = 5;
            s.data = [x, y, w, h].iter().flat_map(|v| v.to_le_bytes()).collect();
            5
        }
        Some(StreamEvent::OpenKeyboard) => {
            // A click put the cursor in a text field: bring up the keyboard.
            s.kind = 6;
            s.data = Vec::new();
            6
        }
        Some(StreamEvent::PointerFollowsTaps) => {
            // The host puts its pointer where a tap is: tap to click there.
            s.kind = 7;
            s.data = Vec::new();
            7
        }
        None => {
            s.kind = -1;
            -1
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventWidth(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jint {
    unsafe { session(handle) }.map_or(0, |s| s.width)
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventHeight(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jint {
    unsafe { session(handle) }.map_or(0, |s| s.height)
}

/// 0 = H.264, 1 = HEVC.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventCodec(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jint {
    unsafe { session(handle) }.map_or(0, |s| s.codec)
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventKeyframe(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jboolean {
    u8::from(unsafe { session(handle) }.is_some_and(|s| s.keyframe))
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventPts(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jlong {
    unsafe { session(handle) }.map_or(0, |s| s.pts_value)
}

/// The current event's Annex-B bytes as a fresh `byte[]` (parameter sets for a
/// Start event, NAL units for a Frame); null on a bad handle.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeEventData<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
) -> jbyteArray {
    let Some(s) = (unsafe { session(handle) }) else {
        return std::ptr::null_mut();
    };
    match env.byte_array_from_slice(&s.data) {
        Ok(arr) => arr.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

// ---- upstream input ------------------------------------------------------

/// Key by USB-HID usage id (e.g. 0x4E = Page Down). The clicker's core call.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendKey(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    hid_code: jint,
    pressed: jboolean,
) {
    send_input(handle, Input::Key { code: hid_code as u32, pressed: pressed != 0 });
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendMouseMove(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jfloat,
    y: jfloat,
) {
    send_input(handle, Input::MouseMove { x, y });
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendMouseMoveRelative(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    dx: jfloat,
    dy: jfloat,
) {
    send_input(handle, Input::MouseMoveRelative { dx, dy });
}

/// `button`: 0 = left, 1 = right, 2 = middle.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendMouseButton(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    button: jint,
    pressed: jboolean,
) {
    let button = match button {
        1 => Button::Right,
        2 => Button::Middle,
        _ => Button::Left,
    };
    send_input(handle, Input::MouseButton { button, pressed: pressed != 0 });
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendScroll(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    dx: jfloat,
    dy: jfloat,
) {
    send_input(handle, Input::Scroll { dx, dy });
}

/// `phase`: 0 = began, 1 = moved, 2 = ended, 3 = cancelled.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendTouch(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    id: jint,
    phase: jint,
    x: jfloat,
    y: jfloat,
) {
    let phase = match phase {
        1 => TouchPhase::Moved,
        2 => TouchPhase::Ended,
        3 => TouchPhase::Cancelled,
        _ => TouchPhase::Began,
    };
    send_input(handle, Input::Touch { id: id as u32, phase, x, y });
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendSecondaryClick(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jfloat,
    y: jfloat,
) {
    send_input(handle, Input::Gesture(Gesture::SecondaryClick { x, y }));
}

/// Ask the host to pre-scan the open document for next-slide look-ahead.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeScanDeck(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    send_input(handle, Input::ScanDeck);
}

/// Ask the host to (re)send its list of open windows.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeListWindows(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    send_input(handle, Input::ListWindows);
}

/// Bring the host window with `id` (from a WindowList event) to the foreground.
/// If `start_show` is set, the host also starts its slideshow (F5) afterwards.
#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeFocusWindow(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    id: jlong,
    start_show: jboolean,
) {
    send_input(handle, Input::FocusWindow { id, start_show: start_show != 0 });
}

#[no_mangle]
pub extern "system" fn Java_com_universalsim_extender_ExtenderNative_nativeSendText<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    text: JString<'local>,
) {
    if let Ok(text) = env.get_string(&text) {
        send_input(handle, Input::Text { text: text.into() });
    }
}
