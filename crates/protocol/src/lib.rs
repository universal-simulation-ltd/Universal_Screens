//! ExtenderScreen wire protocol: message types and framing shared by host and client.
//!
//! Portable, platform-agnostic — no macOS/Windows dependencies live here so the
//! same protocol code compiles on every host and client.

use std::io::{self, Read, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Protocol version negotiated during the connection handshake. Bumped to 2 in
/// M5: [`ClientHello`] gained a `capture_mode` field and [`Input`] gained the
/// touch/gesture/text variants. Bumped in M6: v3 added [`Message::Snapshot`] (a
/// still-image preview an input-only host pushes to a clicker), v4 added
/// [`Message::HostInfo`] (the host's OS + name, for labelling saved connections).
/// v5 added [`Input::ScanDeck`] and a `slot` on [`Message::Snapshot`], for the
/// clicker's next-slide look-ahead. v6 added [`Message::WindowList`] plus
/// [`Input::ListWindows`] / [`Input::FocusWindow`], so a clicker can refocus the
/// host window that should receive its keys. The host warns (but proceeds) on a
/// version skew. v7 added a `start_show` flag to [`Input::FocusWindow`]. v8 added
/// a `platform` field to [`ClientHello`] so a host can show the device type. v9
/// added a `pin` field for the host's optional 4-digit pairing code. v10 added a
/// `device_name` field so a host can label a virtual display by the connecting
/// device (e.g. "James's iPhone"). v11 added [`Message::Focus`], which a host
/// sends only to a client whose hello says v11 or later ([`sends_focus`]). v12
/// added [`Message::OpenKeyboard`], likewise only for v12+ ([`sends_keyboard`]).
/// v13 added [`Message::PointerFollowsTaps`], only for v13+ ([`sends_pointer_follows`]).
pub const PROTOCOL_VERSION: u32 = 13;

/// The first protocol version whose clients understand [`Message::Focus`].
pub const FOCUS_SINCE: u32 = 11;

/// Whether a client that said `protocol_version` in its hello may be sent
/// [`Message::Focus`].
///
/// ⚠️ A client reads messages until one fails to decode, then ends the stream,
/// so an older phone or browser sent a `Focus` would lose its picture. Every
/// host checks this before sending one.
pub fn sends_focus(protocol_version: u32) -> bool {
    protocol_version >= FOCUS_SINCE
}

/// The first protocol version whose clients understand [`Message::OpenKeyboard`].
pub const KEYBOARD_SINCE: u32 = 12;

/// Whether a client that said `protocol_version` in its hello may be sent
/// [`Message::OpenKeyboard`] (see the warning on [`sends_focus`]).
pub fn sends_keyboard(protocol_version: u32) -> bool {
    protocol_version >= KEYBOARD_SINCE
}

/// Where an absolute move ([`Input::MouseMove`], `x` and `y` from 0 to 1 across
/// the streamed frame) lands on a host's screen, given the streamed screen as
/// `(left, top, width, height)` in the pointer's pixels. Kept on that screen.
pub fn place_on_screen(screen: (i32, i32, u32, u32), x: f32, y: f32) -> (i32, i32) {
    let (left, top, w, h) = screen;
    let along = |v: f32, len: u32| {
        let len = len.max(1);
        ((v.clamp(0.0, 1.0) * len as f32) as i64).min(i64::from(len) - 1) as i32
    };
    (left + along(x, w), top + along(y, h))
}

/// The first protocol version whose clients understand [`Message::PointerFollowsTaps`].
pub const POINTER_FOLLOWS_SINCE: u32 = 13;

/// Whether a client that said `protocol_version` in its hello may be sent
/// [`Message::PointerFollowsTaps`] (see the warning on [`sends_focus`]).
pub fn sends_pointer_follows(protocol_version: u32) -> bool {
    protocol_version >= POINTER_FOLLOWS_SINCE
}

/// Video codec used for the encoded frame stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
}

/// How the client wants the host to source the streamed frames. Defaults to the
/// existing "extend" behaviour, so a client that doesn't care gets a virtual
/// second screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaptureMode {
    /// Create + capture a virtual display sized to the client (the "extend" use
    /// case from M3). The host sizes the virtual display to the client's hello.
    #[default]
    VirtualDisplay,
    /// Capture the host's existing primary display and route input to it — i.e.
    /// remotely control the real desktop (the "control" use case from M5).
    MirrorPrimary,
    /// Accept input only — the host injects events but streams no video. For a
    /// presentation clicker, where the client just sends keystrokes and wants no
    /// battery/bandwidth cost (M6c). A host that doesn't support it can treat it
    /// like `MirrorPrimary` and simply stream anyway. Appended last so the
    /// existing `postcard` discriminants stay stable.
    ControlOnly,
}

/// A message on the host -> client stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    /// Sent once at stream start: geometry, codec, and the codec parameter
    /// sets (SPS/PPS for H.264) the client needs to build its decoder.
    StreamStart {
        width: u32,
        height: u32,
        codec: Codec,
        parameter_sets: Vec<Vec<u8>>,
    },
    /// One encoded frame (AVCC: length-prefixed NAL units).
    Frame {
        pts_value: i64,
        pts_timescale: i32,
        keyframe: bool,
        data: Vec<u8>,
    },
    /// A standalone still image of the host screen (`data` is JPEG-encoded). Used
    /// by an input-only host (the clicker's [`CaptureMode::ControlOnly`]) to push a
    /// lightweight slide preview without a continuous video stream — slides are
    /// static, so a still refreshed on each change is enough. Appended last so the
    /// existing `StreamStart`/`Frame` `postcard` discriminants stay stable.
    ///
    /// `slot` says which slide this preview is, relative to the current position:
    /// `0` = current (a live capture), `-1` = previous, `+1` = next (both from the
    /// host's pre-scan cache). An empty `data` for an adjacent slot means "no slide
    /// there" (e.g. at the start/end), so the client clears that tile.
    Snapshot {
        width: u32,
        height: u32,
        slot: i32,
        data: Vec<u8>,
    },
    /// The host's identity, sent once right after the handshake so a client can
    /// label and icon a saved connection for quick reconnect. `os` is a short
    /// lowercase tag (`"windows"`, `"macos"`, `"linux"`); `name` is the host's
    /// machine name. Appended last to keep existing discriminants stable.
    HostInfo {
        os: String,
        name: String,
    },
    /// The host's open top-level windows as `(id, title)` pairs, so a clicker can
    /// pick one to bring to the foreground (its keystrokes go to whatever's
    /// focused). `id` is an opaque host handle echoed back in [`Input::FocusWindow`].
    /// Sent on connect and on [`Input::ListWindows`].
    WindowList {
        windows: Vec<(i64, String)>,
    },
    /// Where typing would land on the streamed screen: the text cursor, else
    /// the focused control, as a rectangle in 1/65535ths of the frame from its
    /// top left ([`FOCUS_UNIT`]; whole numbers keep `Message: Eq`).
    /// `w == 0 && h == 0` means not known, or not on this screen. Sent when it changes, so a phone whose keyboard covers half the
    /// picture can zoom to the field it is typing into. Appended last to keep
    /// existing discriminants stable; only for v11+ clients ([`sends_focus`]).
    Focus { x: u16, y: u16, w: u16, h: u16 },
    /// The click the client just sent put the cursor in a text field: a phone
    /// may bring up its keyboard, as tapping a text field on the phone itself
    /// would. Appended last; only for v12+ clients ([`sends_keyboard`]).
    OpenKeyboard,
    /// This host puts its pointer where an [`Input::MouseMove`] says, on the
    /// streamed screen, so a phone in Remote control can click where a finger
    /// taps instead of working as a trackpad. Sent once, after
    /// [`Message::StreamStart`]. A host that doesn't send it may ignore
    /// absolute positions (Windows and Linux did before v13). Appended last;
    /// only for v13+ clients ([`sends_pointer_follows`]).
    PointerFollowsTaps,
}

/// [`Message::Focus`]'s unit: the frame's width (or height) is this many.
pub const FOCUS_UNIT: f64 = 65535.0;

impl Message {
    /// A [`Message::Focus`] for `rect` (x, y, w, h in the same units as
    /// `frame`, e.g. points in global screen coordinates) on the display at
    /// `frame`, or the "not known" one when `rect` is missing or its centre is
    /// not on that display.
    pub fn focus_on(rect: Option<(f64, f64, f64, f64)>, frame: (f64, f64, f64, f64)) -> Self {
        let none = Message::Focus { x: 0, y: 0, w: 0, h: 0 };
        let unit = |v: f64| (v.clamp(0.0, 1.0) * FOCUS_UNIT).round() as u16;
        let (fx, fy, fw, fh) = frame;
        let Some((x, y, w, h)) = rect else { return none };
        if fw <= 0.0 || fh <= 0.0 || w < 0.0 || h < 0.0 {
            return none;
        }
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        if cx < fx || cy < fy || cx > fx + fw || cy > fy + fh {
            return none;
        }
        Message::Focus {
            x: unit((x - fx) / fw),
            y: unit((y - fy) / fh),
            w: unit(w / fw).max(1),
            h: unit(h / fh).max(1),
        }
    }
}

/// The first message a client sends upstream, immediately after connecting and
/// before any [`Input`]. Carries the protocol version (so the host can detect a
/// mismatch), the client's full panel resolution in physical pixels (so the host
/// can size a virtual display to match), and the requested [`CaptureMode`].
///
/// Note: this struct is `postcard`-encoded as its fields in order, so the
/// `capture_mode` field added in protocol v2 is *not* wire-compatible with a v1
/// peer — both ends must be built from the same protocol version. The version
/// field lets the host detect and warn about a skew.
// Not `Copy`: the `device_name` String added in v10 owns a heap allocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientHello {
    pub protocol_version: u32,
    pub width: u32,
    pub height: u32,
    pub capture_mode: CaptureMode,
    /// The client's OS, so a host can label the connection by device type (v8).
    pub platform: ClientPlatform,
    /// The host's 4-digit pairing code, echoed back by the client (v9). `0` means
    /// "none supplied"; a host with pairing enabled rejects a mismatch.
    pub pin: u32,
    /// A human-readable name for this device (e.g. "James's iPhone"), used by a
    /// host to label a virtual display (v10). Empty = none supplied; a host then
    /// falls back to a generic label from [`ClientPlatform::device_label`].
    pub device_name: String,
}

/// A client -> host input event. Pointer coordinates are normalized to the
/// streamed frame (`[0, 1]` from the top-left), so they're independent of the
/// client window size and the host display resolution.
///
/// The touch/gesture/text variants were added in protocol v2 for mobile clients.
/// They're appended after `Key` so the existing variants keep their `postcard`
/// discriminants; a v1 host simply never receives the new ones. `Input` is no
/// longer `Copy` because [`Input::Text`] owns a `String`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Input {
    /// Absolute pointer position within the streamed frame.
    MouseMove { x: f32, y: f32 },
    /// Relative pointer motion in points (used in pointer-locked control mode).
    MouseMoveRelative { dx: f32, dy: f32 },
    /// A mouse button changed state.
    MouseButton { button: Button, pressed: bool },
    /// Wheel scroll in lines (positive `dy` scrolls up, positive `dx` right).
    Scroll { dx: f32, dy: f32 },
    /// A key changed state. `code` is a platform-neutral key identifier the host
    /// maps to its OS keycode.
    Key { code: u32, pressed: bool },
    /// A touch/pen contact changed. `id` distinguishes simultaneous fingers;
    /// `x`/`y` are normalized to the frame like [`Input::MouseMove`]. The host
    /// drives the pointer with these, treating a single contact's begin/move/end
    /// as a left press/drag/release at the contact point.
    Touch { id: u32, phase: TouchPhase, x: f32, y: f32 },
    /// A high-level gesture pre-classified on the client (where the touch history
    /// lives). See [`Gesture`].
    Gesture(Gesture),
    /// Committed Unicode text from a soft keyboard / IME, which can't be expressed
    /// as physical [`Input::Key`] scancodes. The host synthesizes a keystroke
    /// carrying the string.
    Text { text: String },
    /// Ask a clicker host to pre-scan the open document into its slide cache, so it
    /// can preview the *upcoming* slide: the host pages through to the end and
    /// returns to the start, capturing each page. A host that doesn't support
    /// look-ahead ignores it. Appended last to keep existing discriminants stable.
    ScanDeck,
    /// Ask the host to (re)send its [`Message::WindowList`].
    ListWindows,
    /// Bring the host window with this id (from [`Message::WindowList`]) to the
    /// foreground, so subsequent keystrokes land in it. If `start_show` is set, the
    /// host also sends F5 afterwards to start the slideshow / presenter mode.
    FocusWindow { id: i64, start_show: bool },
    /// Put the virtual display this client is showing on the given side of the
    /// host's main display (a second screen sitting to the LEFT of a Mac should
    /// not have to be dragged into place in System Settings). The host also
    /// remembers the side for this device. A host without virtual displays, or
    /// one that can't arrange them, ignores it. Appended last to keep existing
    /// discriminants stable.
    ///
    /// ⚠️ A host older than this variant fails to decode it and stops reading
    /// input for the session, so a client sends it only when the user asks.
    PlaceDisplay { side: DisplaySide },
}

/// Where a second screen sits relative to the host's main display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DisplaySide {
    Left,
    Right,
    Above,
    Below,
}

impl DisplaySide {
    pub const ALL: [DisplaySide; 4] =
        [DisplaySide::Left, DisplaySide::Right, DisplaySide::Above, DisplaySide::Below];

    /// Lowercase name, for command-line flags and saved settings.
    pub fn as_str(self) -> &'static str {
        match self {
            DisplaySide::Left => "left",
            DisplaySide::Right => "right",
            DisplaySide::Above => "above",
            DisplaySide::Below => "below",
        }
    }

    /// The inverse of [`Self::as_str`] (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.as_str().eq_ignore_ascii_case(s.trim()))
    }
}

/// The lifecycle phase of a touch contact (mirrors the common touch APIs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

/// A high-level gesture, classified on the client and sent ready to act on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Gesture {
    /// Pinch scale factor relative to the gesture's start (`1.0` = unchanged).
    Pinch { scale: f32 },
    /// A secondary-click request (e.g. long-press) at a normalized point.
    SecondaryClick { x: f32, y: f32 },
}

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// The client's operating system, carried in [`ClientHello`] so a host can show
/// which kind of device connected. Added to the hello in protocol v8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ClientPlatform {
    #[default]
    Unknown,
    Windows,
    Macos,
    Linux,
    Android,
    Ios,
}

impl ClientPlatform {
    /// The platform this client was built for, from `std::env::consts::OS`.
    #[must_use]
    pub fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Self::Windows,
            "macos" => Self::Macos,
            "linux" => Self::Linux,
            "android" => Self::Android,
            "ios" => Self::Ios,
            _ => Self::Unknown,
        }
    }

    /// A generic human-readable label for this platform, used by a host to name a
    /// virtual display when the client supplied no [`ClientHello::device_name`].
    #[must_use]
    pub fn device_label(self) -> &'static str {
        match self {
            Self::Windows => "Windows PC",
            Self::Macos => "Mac",
            Self::Linux => "Linux PC",
            Self::Android => "Android device",
            Self::Ios => "iOS device",
            Self::Unknown => "Universal Screens",
        }
    }
}

/// Write a length-prefixed, postcard-encoded value to a stream. Used for every
/// framed message in both directions ([`Message`] downstream, [`Input`] upstream).
///
/// # Errors
/// Returns an error if encoding fails or the underlying writer errors.
pub fn write_framed<W: Write, T: Serialize>(w: &mut W, msg: &T) -> io::Result<()> {
    let body = postcard::to_stdvec(msg).map_err(io::Error::other)?;
    let len = u32::try_from(body.len()).map_err(|_| io::Error::other("message too large"))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&body)?;
    Ok(())
}

/// Optional settings a client appends after its [`ClientHello`], in the same
/// frame (added 2026-11-18, protocol still v10).
///
/// ⚠️ Why a trailing block rather than new `ClientHello` fields: postcard
/// encodes a struct as its fields in order, so a new field would break every
/// host that decodes the old shape, and every phone client still sending it.
/// `postcard::from_bytes` ignores bytes after the value, so an older host reads
/// the hello and skips this; a newer host reads it with [`read_hello`], and a
/// hello without it decodes to [`HelloExtras::default`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloExtras {
    /// How big things should look on a second screen, as a percentage, like
    /// Windows' display scaling: 150 = everything one and a half times the
    /// size, so a 2880×1800 panel "looks like" 1920×1200. 100 = 1:1.
    pub scale_percent: u16,
}

impl Default for HelloExtras {
    fn default() -> Self {
        Self { scale_percent: 100 }
    }
}

impl HelloExtras {
    /// The supported range, matching what Windows offers.
    pub const MIN_SCALE: u16 = 100;
    pub const MAX_SCALE: u16 = 300;

    /// `scale_percent` held to the supported range.
    pub fn scale(self) -> u16 {
        self.scale_percent.clamp(Self::MIN_SCALE, Self::MAX_SCALE)
    }
}

/// Write a [`ClientHello`] followed by its [`HelloExtras`], as one frame.
///
/// # Errors
/// Returns an error if the write fails.
pub fn write_hello<W: Write>(w: &mut W, hello: &ClientHello, extras: &HelloExtras) -> io::Result<()> {
    let mut body = postcard::to_stdvec(hello).map_err(io::Error::other)?;
    body.extend(postcard::to_stdvec(extras).map_err(io::Error::other)?);
    let len = u32::try_from(body.len()).map_err(|_| io::Error::other("message too large"))?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&body)
}

/// Read a hello frame: the [`ClientHello`], and its [`HelloExtras`] if the
/// client sent any (else the defaults).
///
/// # Errors
/// Returns an error if the stream ends or the hello itself doesn't decode.
pub fn read_hello<R: Read>(r: &mut R) -> io::Result<(ClientHello, HelloExtras)> {
    let body = read_frame(r)?;
    let (hello, rest) = postcard::take_from_bytes::<ClientHello>(&body).map_err(io::Error::other)?;
    let extras = postcard::from_bytes::<HelloExtras>(rest).unwrap_or_default();
    Ok((hello, extras))
}

/// The largest frame body [`read_frame`] will accept: 64 MiB.
///
/// ⚠️ The length prefix is read from the peer **before** anything has proved who
/// the peer is — a plaintext `ClientHello` is the authentication. Trusting it
/// let any machine on the network make a host allocate 4 GiB by sending four
/// `0xFF` bytes, and repeat that per connection until the allocator gave up and
/// the process aborted. Real frames are nowhere near this: an `Input` or a hello
/// is tens of bytes, and the largest legitimate message, a keyframe of a 5K
/// display, is a few megabytes.
pub const MAX_FRAME_LEN: usize = 64 * 1024 * 1024;

/// Read one length-prefixed frame body (4-byte little-endian length + body),
/// without decoding it. The single implementation of the framing's read side:
/// [`read_framed`] decodes on top of it, and the WebSocket bridge, which only
/// forwards bytes, uses it as is.
///
/// The body grows as bytes actually arrive rather than being allocated at the
/// declared size up front, so a peer that claims a large frame and then sends
/// little costs only what it sent.
///
/// # Errors
/// Returns an error if the stream ends early or the declared length exceeds
/// [`MAX_FRAME_LEN`].
pub fn read_frame<R: Read>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    r.read_exact(&mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > MAX_FRAME_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("frame of {len} bytes exceeds the {MAX_FRAME_LEN}-byte limit"),
        ));
    }
    let mut body = Vec::with_capacity(len.min(64 * 1024));
    let got = r.take(len as u64).read_to_end(&mut body)?;
    if got != len {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "stream ended mid-frame"));
    }
    Ok(body)
}

/// Read a length-prefixed, postcard-encoded value from a stream.
///
/// # Errors
/// Returns an error if the stream ends, the length is invalid (including over
/// [`MAX_FRAME_LEN`]), or decoding fails.
pub fn read_framed<R: Read, T: DeserializeOwned>(r: &mut R) -> io::Result<T> {
    decode_frame(&read_frame(r)?)
}

/// Decode a frame body that [`read_frame`] returned. Reading and decoding
/// apart lets a reader tell "the connection ended" (the read fails) from "a
/// whole frame arrived that this build doesn't understand" (the decode fails),
/// and carry on after the second: the macOS host's input loop skips an `Input`
/// from a newer client rather than treating it as the client hanging up.
///
/// # Errors
/// Returns an error if `body` isn't a postcard encoding of `T`.
pub fn decode_frame<T: DeserializeOwned>(body: &[u8]) -> io::Result<T> {
    postcard::from_bytes(body).map_err(io::Error::other)
}

/// Report whether an AVCC bitstream contains a keyframe (an IRAP access unit):
/// an H.264 IDR slice (NAL type 5) or an HEVC IRAP NAL (types 16..=23).
///
/// `data` is the length-prefixed NAL stream VideoToolbox emits (4-byte
/// big-endian prefixes). The host uses this to set [`Message::Frame`]'s
/// `keyframe` flag; the client uses it to know when it can start decoding.
/// Malformed or truncated input reports `false` (unknown ⇒ not a keyframe).
#[must_use]
pub fn is_keyframe(codec: Codec, data: &[u8]) -> bool {
    nal_units(data).any(|nal| match codec {
        // H.264: nal_unit_type is the low 5 bits; 5 = IDR slice.
        Codec::H264 => nal.first().is_some_and(|&b| b & 0x1F == 5),
        // HEVC: nal_unit_type is bits 1..=6 of the first header byte; the
        // IRAP range 16..=23 (BLA/IDR/CRA) are the random-access pictures.
        Codec::Hevc => nal.first().is_some_and(|&b| (16..=23).contains(&((b >> 1) & 0x3F))),
    })
}

/// Append the NAL units of an AVCC buffer (4-byte big-endian length prefixes, as
/// VideoToolbox emits) to `out` in Annex-B form — each NAL prefixed with the
/// start code `00 00 00 01`. This is the form software decoders like openh264
/// expect, so a cross-platform client can feed frames straight through.
pub fn append_annex_b(out: &mut Vec<u8>, avcc: &[u8]) {
    for nal in nal_units(avcc) {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(nal);
    }
}

/// Build an Annex-B stream from the raw parameter-set NALs (SPS/PPS) carried in
/// [`Message::StreamStart`], each prefixed with a start code — used to prime a
/// decoder before the first frame.
#[must_use]
pub fn annex_b_parameter_sets(parameter_sets: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for nal in parameter_sets {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(nal);
    }
    out
}

/// Iterate the NAL unit payloads in an AVCC buffer (each prefixed by a 4-byte
/// big-endian length). Stops at the first truncated or zero-length prefix.
fn nal_units(mut data: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let (len_bytes, rest) = data.split_at_checked(4)?;
        let len = u32::from_be_bytes(len_bytes.try_into().unwrap()) as usize;
        let (nal, tail) = rest.split_at_checked(len)?;
        if nal.is_empty() {
            return None;
        }
        data = tail;
        Some(nal)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build an AVCC buffer (4-byte big-endian length prefix per NAL) from a
    /// list of raw NAL unit payloads.
    fn avcc(nals: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for nal in nals {
            out.extend_from_slice(&u32::try_from(nal.len()).unwrap().to_be_bytes());
            out.extend_from_slice(nal);
        }
        out
    }

    #[test]
    fn an_oversized_length_prefix_is_refused_before_allocating() {
        // Four 0xFF bytes claim a 4 GiB frame. It must fail at once, not try.
        let mut cursor = io::Cursor::new(vec![0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        let err = read_framed::<_, ClientHello>(&mut cursor).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);

        let just_over = u32::try_from(MAX_FRAME_LEN + 1).unwrap().to_le_bytes();
        assert!(read_frame(&mut io::Cursor::new(just_over.to_vec())).is_err());
    }

    #[test]
    fn a_frame_cut_short_is_an_eof_not_a_short_body() {
        // Claims 100 bytes, delivers 3.
        let mut buf = 100u32.to_le_bytes().to_vec();
        buf.extend_from_slice(&[1, 2, 3]);
        let err = read_frame(&mut io::Cursor::new(buf)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn read_frame_returns_the_raw_body_written_by_write_framed() {
        let hello = ClientHello {
            protocol_version: PROTOCOL_VERSION,
            width: 1,
            height: 2,
            capture_mode: CaptureMode::ControlOnly,
            platform: ClientPlatform::Linux,
            pin: 0,
            device_name: String::new(),
        };
        let mut buf = Vec::new();
        write_framed(&mut buf, &hello).unwrap();
        let body = read_frame(&mut io::Cursor::new(buf)).unwrap();
        assert_eq!(body, postcard::to_stdvec(&hello).unwrap());
    }

    #[test]
    fn focus_is_normalised_to_the_display_it_is_on() {
        // A 1440×900 display at x = -1440 (left of the main one).
        let frame = (-1440.0, 0.0, 1440.0, 900.0);
        assert_eq!(
            Message::focus_on(Some((-720.0, 450.0, 144.0, 18.0)), frame),
            Message::Focus { x: 32768, y: 32768, w: 6554, h: 1311 }
        );
        // On another display, or not known: the "none" message.
        let none = Message::Focus { x: 0, y: 0, w: 0, h: 0 };
        assert_eq!(Message::focus_on(Some((100.0, 100.0, 10.0, 10.0)), frame), none);
        assert_eq!(Message::focus_on(None, frame), none);
    }

    #[test]
    fn focus_goes_only_to_clients_that_can_read_it() {
        assert!(!sends_focus(10));
        assert!(sends_focus(11));
        assert!(sends_focus(PROTOCOL_VERSION));
    }

    #[test]
    fn open_keyboard_goes_only_to_clients_that_can_read_it() {
        assert!(!sends_keyboard(11));
        assert!(sends_keyboard(12));
        assert!(sends_keyboard(PROTOCOL_VERSION));
        // Appended after Focus (5): every earlier message keeps its number.
        assert_eq!(postcard::to_allocvec(&Message::OpenKeyboard).unwrap(), [6]);
    }

    #[test]
    fn an_absolute_move_lands_on_the_streamed_screen() {
        // A primary at 150%: physical pixels from the origin.
        assert_eq!(place_on_screen((0, 0, 2880, 1800), 0.5, 0.5), (1440, 900));
        assert_eq!(place_on_screen((0, 0, 2880, 1800), 0.0, 0.0), (0, 0));
        // The far edge stays on the screen, and out-of-range input is clamped.
        assert_eq!(place_on_screen((0, 0, 2880, 1800), 1.0, 1.0), (2879, 1799));
        assert_eq!(place_on_screen((0, 0, 2880, 1800), -0.2, 1.7), (0, 1799));
        // A second screen to the left of the primary.
        assert_eq!(place_on_screen((-1920, 0, 1920, 1080), 0.25, 0.5), (-1440, 540));
    }

    #[test]
    fn pointer_follows_taps_goes_only_to_clients_that_can_read_it() {
        assert!(!sends_pointer_follows(12));
        assert!(sends_pointer_follows(13));
        assert!(sends_pointer_follows(PROTOCOL_VERSION));
        // Appended after OpenKeyboard (6): every earlier message keeps its number.
        assert_eq!(postcard::to_allocvec(&Message::PointerFollowsTaps).unwrap(), [7]);
    }

    #[test]
    fn focus_roundtrips() {
        let mut buf = Vec::new();
        let m = Message::Focus { x: 16384, y: 32768, w: 6554, h: 1311 };
        write_framed(&mut buf, &m).unwrap();
        assert_eq!(read_framed::<_, Message>(&mut buf.as_slice()).unwrap(), m);
    }

    #[test]
    fn message_roundtrip_over_a_buffer() {
        let msgs = vec![
            Message::StreamStart {
                width: 1920,
                height: 1080,
                codec: Codec::H264,
                parameter_sets: vec![vec![1, 2, 3, 4], vec![5, 6]],
            },
            Message::Frame {
                pts_value: 7,
                pts_timescale: 60,
                keyframe: true,
                data: vec![0, 1, 2, 3, 4, 5],
            },
            Message::Frame {
                pts_value: 8,
                pts_timescale: 60,
                keyframe: false,
                data: vec![9, 9, 9],
            },
            Message::Snapshot {
                width: 960,
                height: 540,
                slot: 0,
                data: vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3],
            },
            Message::Snapshot { width: 0, height: 0, slot: -1, data: vec![] },
            Message::Snapshot { width: 480, height: 270, slot: 1, data: vec![9, 9] },
            Message::HostInfo {
                os: "windows".to_string(),
                name: "DESKTOP-ABC123".to_string(),
            },
            Message::WindowList {
                windows: vec![(12345, "slides.pdf — Edge".to_string()), (67890, "Notes".to_string())],
            },
        ];

        let mut buf = Vec::new();
        for m in &msgs {
            write_framed(&mut buf, m).unwrap();
        }

        let mut cursor = io::Cursor::new(buf);
        for expected in &msgs {
            let got: Message = read_framed(&mut cursor).unwrap();
            assert_eq!(&got, expected);
        }
    }

    fn sample_hello() -> ClientHello {
        ClientHello {
            protocol_version: PROTOCOL_VERSION,
            width: 2880,
            height: 1800,
            capture_mode: CaptureMode::VirtualDisplay,
            platform: ClientPlatform::Windows,
            pin: 0,
            device_name: "SPECTRE".to_owned(),
        }
    }

    #[test]
    fn an_older_host_still_reads_a_hello_with_extras() {
        let mut buf = Vec::new();
        write_hello(&mut buf, &sample_hello(), &HelloExtras { scale_percent: 150 }).unwrap();
        // What every host before HelloExtras does:
        let old: ClientHello = read_framed(&mut io::Cursor::new(&buf)).unwrap();
        assert_eq!(old, sample_hello());
        // And a new one gets both:
        let (hello, extras) = read_hello(&mut io::Cursor::new(&buf)).unwrap();
        assert_eq!(hello, sample_hello());
        assert_eq!(extras.scale_percent, 150);
    }

    #[test]
    fn a_hello_without_extras_means_100_percent() {
        let mut buf = Vec::new();
        write_framed(&mut buf, &sample_hello()).unwrap();
        let (_, extras) = read_hello(&mut io::Cursor::new(&buf)).unwrap();
        assert_eq!(extras, HelloExtras::default());
        assert_eq!(HelloExtras { scale_percent: 40 }.scale(), 100);
        assert_eq!(HelloExtras { scale_percent: 900 }.scale(), 300);
    }

    #[test]
    fn place_display_keeps_the_older_discriminants() {
        // Appended after FocusWindow (index 10), so it must encode as 11: every
        // earlier variant keeps its wire number for older peers.
        let bytes = postcard::to_allocvec(&Input::PlaceDisplay { side: DisplaySide::Right }).unwrap();
        assert_eq!(bytes, [11, 1]);
    }

    #[test]
    fn display_sides_parse_from_their_names() {
        for side in DisplaySide::ALL {
            assert_eq!(DisplaySide::parse(side.as_str()), Some(side));
        }
        assert_eq!(DisplaySide::parse(" Right "), Some(DisplaySide::Right));
        assert_eq!(DisplaySide::parse("middle"), None);
    }

    #[test]
    fn input_messages_round_trip() {
        let inputs = vec![
            Input::MouseMove { x: 0.25, y: 0.75 },
            Input::MouseMoveRelative { dx: -3.5, dy: 8.0 },
            Input::MouseButton { button: Button::Left, pressed: true },
            Input::MouseButton { button: Button::Right, pressed: false },
            Input::Scroll { dx: -1.0, dy: 2.5 },
            Input::Key { code: 42, pressed: true },
            Input::Touch { id: 1, phase: TouchPhase::Began, x: 0.1, y: 0.2 },
            Input::Touch { id: 1, phase: TouchPhase::Moved, x: 0.3, y: 0.4 },
            Input::Touch { id: 1, phase: TouchPhase::Ended, x: 0.5, y: 0.6 },
            Input::Gesture(Gesture::Pinch { scale: 1.5 }),
            Input::Gesture(Gesture::SecondaryClick { x: 0.4, y: 0.9 }),
            Input::Text { text: "héllo, 世界 🌍".to_string() },
            Input::ScanDeck,
            Input::ListWindows,
            Input::FocusWindow { id: 1234567890, start_show: true },
            Input::PlaceDisplay { side: DisplaySide::Left },
            Input::PlaceDisplay { side: DisplaySide::Below },
        ];

        let mut buf = Vec::new();
        for input in &inputs {
            write_framed(&mut buf, input).unwrap();
        }

        let mut cursor = io::Cursor::new(buf);
        for expected in &inputs {
            let got: Input = read_framed(&mut cursor).unwrap();
            assert_eq!(&got, expected);
        }
    }

    #[test]
    fn client_hello_round_trips_with_capture_mode() {
        for mode in [
            CaptureMode::VirtualDisplay,
            CaptureMode::MirrorPrimary,
            CaptureMode::ControlOnly,
        ] {
            let hello = ClientHello {
                protocol_version: PROTOCOL_VERSION,
                width: 2560,
                height: 1440,
                capture_mode: mode,
                platform: ClientPlatform::Android,
                pin: 1234,
                device_name: "Pixel 8".to_string(),
            };
            let mut buf = Vec::new();
            write_framed(&mut buf, &hello).unwrap();
            let got: ClientHello = read_framed(&mut io::Cursor::new(buf)).unwrap();
            assert_eq!(got, hello);
        }
    }

    #[test]
    fn capture_mode_defaults_to_virtual_display() {
        assert_eq!(CaptureMode::default(), CaptureMode::VirtualDisplay);
    }

    #[test]
    fn h264_idr_access_unit_is_a_keyframe() {
        // SPS (type 7), PPS (type 8), IDR slice (type 5).
        let au = avcc(&[&[0x67, 0x42, 0x00], &[0x68, 0xce], &[0x65, 0x88, 0x84]]);
        assert!(is_keyframe(Codec::H264, &au));
    }

    #[test]
    fn h264_non_idr_slice_is_not_a_keyframe() {
        // A single non-IDR coded slice (type 1).
        let au = avcc(&[&[0x41, 0x9a, 0x00]]);
        assert!(!is_keyframe(Codec::H264, &au));
    }

    #[test]
    fn hevc_idr_is_a_keyframe_but_trailing_picture_is_not() {
        // IDR_W_RADL is NAL type 19 -> first header byte (19 << 1) = 0x26.
        assert!(is_keyframe(Codec::Hevc, &avcc(&[&[0x26, 0x01, 0x00]])));
        // TRAIL_R is type 1 -> 0x02; not in the IRAP range.
        assert!(!is_keyframe(Codec::Hevc, &avcc(&[&[0x02, 0x01, 0x00]])));
    }

    #[test]
    fn keyframe_in_a_later_nal_is_still_found() {
        let au = avcc(&[&[0x06, 0x00], &[0x65, 0x88]]); // SEI (type 6) then IDR (type 5)
        assert!(is_keyframe(Codec::H264, &au));
    }

    #[test]
    fn malformed_or_truncated_streams_report_not_a_keyframe() {
        assert!(!is_keyframe(Codec::H264, &[]));
        assert!(!is_keyframe(Codec::H264, &[0, 0, 0])); // shorter than one length prefix
        // Length prefix claims 9 bytes but only one follows — stop, don't peek.
        assert!(!is_keyframe(Codec::H264, &[0, 0, 0, 9, 0x65]));
    }

    #[test]
    fn avcc_converts_to_annex_b() {
        let stream = avcc(&[&[0x67, 0x42], &[0x65, 0x88, 0x84]]);
        let mut out = Vec::new();
        append_annex_b(&mut out, &stream);
        assert_eq!(
            out,
            vec![0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x65, 0x88, 0x84]
        );
    }

    #[test]
    fn parameter_sets_become_annex_b() {
        let out = annex_b_parameter_sets(&[vec![0x67, 0x42], vec![0x68, 0xce]]);
        assert_eq!(out, vec![0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x68, 0xce]);
    }
}
