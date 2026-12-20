//! Where typing would land on the Mac: the text cursor of the focused field,
//! else the focused control, read through the Accessibility API (the same
//! permission the host already needs to inject input). Sent to a phone as
//! `Message::Focus` so that, with its keyboard covering half the picture, it
//! can zoom to the field it is typing into (James, 2026-12-20: "when I open the
//! keyboard I would like the screen to focus on the input field it will type
//! into so that it doesn't go behind the osk").
//!
//! It also says when a click from the phone has just put the cursor in a text
//! field (`Message::OpenKeyboard`), so the phone can bring up its keyboard the
//! way tapping a field on the phone itself does (James, 2026-12-20: "can
//! clicking a text input field auto open osk").
//!
//! Polled on its own thread (`Watcher`): an app that is slow to answer
//! Accessibility can hold a query for up to the messaging timeout, and the
//! stream writer must never wait on that.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// A rectangle in global screen points (origin top left of the main display),
/// the coordinates Accessibility and `CGDisplay::bounds` share.
pub(crate) type Rect = (f64, f64, f64, f64);

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type AXUIElementRef = *const c_void;
type AXValueRef = *const c_void;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

const K_AX_VALUE_CGPOINT: u32 = 1;
const K_AX_VALUE_CGSIZE: u32 = 2;
const K_AX_VALUE_CGRECT: u32 = 3;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(el: AXUIElementRef, attr: CFStringRef, value: *mut CFTypeRef) -> i32;
    fn AXUIElementCopyParameterizedAttributeValue(
        el: AXUIElementRef,
        attr: CFStringRef,
        param: CFTypeRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetMessagingTimeout(el: AXUIElementRef, seconds: f32) -> i32;
    fn AXValueGetValue(value: AXValueRef, kind: u32, out: *mut c_void) -> bool;
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithBytes(
        alloc: CFTypeRef,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: bool,
    ) -> CFStringRef;
    fn CFRelease(cf: CFTypeRef);
    fn CFEqual(a: CFTypeRef, b: CFTypeRef) -> bool;
}

/// A CF object we own, released on drop.
struct Owned(CFTypeRef);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cfstr(s: &str) -> Owned {
    Owned(unsafe {
        CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, K_CF_STRING_ENCODING_UTF8, false)
    })
}

fn attr(el: AXUIElementRef, name: &str) -> Option<Owned> {
    let key = cfstr(name);
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el, key.0, &mut out) };
    (err == 0 && !out.is_null()).then_some(Owned(out))
}

fn value<T: Default>(v: &Owned, kind: u32) -> Option<T> {
    let mut out = T::default();
    unsafe { AXValueGetValue(v.0, kind, (&mut out as *mut T).cast()) }.then_some(out)
}

/// What has the keyboard focus on the Mac.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Focused {
    /// The text cursor (or selection), else the focused control's frame.
    pub(crate) rect: Option<Rect>,
    /// The frame of the focused element when it is somewhere to type text.
    pub(crate) field: Option<Rect>,
}

/// Roles of the elements text is typed into. Browsers give an editable web
/// area (a `contenteditable` editor) one of these too.
const TEXT_ROLES: [&str; 3] = ["AXTextField", "AXTextArea", "AXComboBox"];

fn is_text_input(element: AXUIElementRef) -> bool {
    let Some(role) = attr(element, "AXRole") else { return false };
    TEXT_ROLES.iter().any(|r| unsafe { CFEqual(role.0, cfstr(r).0) })
}

fn frame(element: AXUIElementRef) -> Option<Rect> {
    let pos = value::<CGPoint>(&attr(element, "AXPosition")?, K_AX_VALUE_CGPOINT)?;
    let size = value::<CGSize>(&attr(element, "AXSize")?, K_AX_VALUE_CGSIZE)?;
    (size.width > 0.0 && size.height > 0.0).then_some((pos.x, pos.y, size.width, size.height))
}

/// What has the focus now: nothing without Accessibility permission, with
/// nothing focused, or when the app doesn't say.
pub(crate) fn focused() -> Focused {
    if !unsafe { AXIsProcessTrusted() } {
        return Focused::default();
    }
    let system = Owned(unsafe { AXUIElementCreateSystemWide() });
    if system.0.is_null() {
        return Focused::default();
    }
    // An app that is busy (or hung) would otherwise hold this thread for six
    // seconds, the system default.
    unsafe { AXUIElementSetMessagingTimeout(system.0, 0.25) };
    let Some(element) = attr(system.0, "AXFocusedUIElement") else {
        return Focused::default();
    };
    let field = if is_text_input(element.0) { frame(element.0) } else { None };
    Focused { rect: typing_rect(element.0), field }
}

/// The text cursor (or selection) of `element`, else its own frame.
fn typing_rect(element: AXUIElementRef) -> Option<Rect> {

    // The caret: the bounds of the selected range (zero length when nothing
    // is selected). Most text fields, browsers and editors answer this.
    if let Some(range) = attr(element, "AXSelectedTextRange") {
        let key = cfstr("AXBoundsForRange");
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyParameterizedAttributeValue(element, key.0, range.0, &mut out) };
        if err == 0 && !out.is_null() {
            let bounds = Owned(out);
            if let Some(r) = value::<CGRect>(&bounds, K_AX_VALUE_CGRECT) {
                // Some apps answer with an empty rect at the origin: not a caret.
                if r.size.height > 0.0 && (r.origin.x != 0.0 || r.origin.y != 0.0) {
                    return Some(caret(r));
                }
            }
        }
    }

    // Else the focused control's frame, if it is a sensible size: a whole
    // document or web page "focused" says nothing about where the typing goes.
    frame(element).filter(|r| r.3 < 400.0)
}

/// A caret is a hairline: give it some width, so a phone zooming to it has a
/// rectangle to centre rather than a line.
fn caret(r: CGRect) -> Rect {
    let w = r.size.width.max(2.0);
    (r.origin.x, r.origin.y, w, r.size.height)
}

/// A click from the phone, waiting to see whether it put the cursor in a
/// text field.
#[derive(Clone, Copy)]
struct Click {
    at: (f64, f64),
    when: Instant,
    /// The text field focused just before it, if any.
    before: Option<Rect>,
}

/// How long after a click the focus may take to land in a field (an app that
/// opens a window with a text field in it, say).
const CLICK_WAIT: Duration = Duration::from_millis(1200);

/// Whether `click` put the cursor in a text field, by what has the focus now:
/// a click inside the focused field (it may already have had the focus, as
/// when the keyboard was put away and the field is clicked again), or one
/// after which a text field has the focus that didn't before.
fn click_opens_keyboard(click: &Click, now: &Focused) -> bool {
    let Some(f) = now.field else { return false };
    let pad = 6.0;
    let (x, y) = click.at;
    let inside = x >= f.0 - pad && x <= f.0 + f.2 + pad && y >= f.1 - pad && y <= f.1 + f.3 + pad;
    inside || click.before != Some(f)
}

/// Polls [`focused`] on its own thread while the session lasts: every quarter
/// second, and faster for a moment after a click. The stream writer reads
/// [`Watcher::latest`] and sends a `Message::Focus` when it changes, and
/// [`Watcher::take_keyboard_request`] for `Message::OpenKeyboard`.
pub(crate) struct Watcher {
    latest: Arc<Mutex<Focused>>,
    click: Arc<Mutex<Option<Click>>>,
    wants_keyboard: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Watcher {
    pub(crate) fn start() -> Self {
        let latest = Arc::new(Mutex::new(Focused::default()));
        let click: Arc<Mutex<Option<Click>>> = Arc::new(Mutex::new(None));
        let wants_keyboard = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (latest, click, wants, stop) =
                (latest.clone(), click.clone(), wants_keyboard.clone(), stop.clone());
            thread::Builder::new()
                .name("focus-watch".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let now = focused();
                        if let Ok(mut slot) = latest.lock() {
                            *slot = now;
                        }
                        let waiting = match click.lock() {
                            Ok(mut pending) => {
                                if let Some(c) = *pending {
                                    if click_opens_keyboard(&c, &now) {
                                        wants.store(true, Ordering::Relaxed);
                                        *pending = None;
                                    } else if c.when.elapsed() > CLICK_WAIT {
                                        *pending = None;
                                    }
                                }
                                pending.is_some()
                            }
                            Err(_) => false,
                        };
                        thread::sleep(Duration::from_millis(if waiting { 80 } else { 250 }));
                    }
                })
                .ok();
        }
        Self { latest, click, wants_keyboard, stop }
    }

    pub(crate) fn latest(&self) -> Option<Rect> {
        self.latest.lock().ok().and_then(|r| r.rect)
    }

    /// The phone clicked at `at` (global points): watch whether that puts the
    /// cursor in a text field.
    pub(crate) fn clicked(&self, at: (f64, f64)) {
        let before = self.latest.lock().ok().and_then(|f| f.field);
        if let Ok(mut pending) = self.click.lock() {
            *pending = Some(Click { at, when: Instant::now(), before });
        }
    }

    /// Whether a click has put the cursor in a text field since last asked.
    pub(crate) fn take_keyboard_request(&self) -> bool {
        self.wants_keyboard.swap(false, Ordering::Relaxed)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hairline_caret_gets_some_width() {
        let r = CGRect { origin: CGPoint { x: 10.0, y: 20.0 }, size: CGSize { width: 0.0, height: 16.0 } };
        assert_eq!(caret(r), (10.0, 20.0, 2.0, 16.0));
    }

    /// Runs the real query, so it can't fail on a machine without the
    /// permission (it answers None there); it checks the FFI holds together.
    #[test]
    fn asking_does_not_crash() {
        let _ = focused();
    }

    fn click(at: (f64, f64), before: Option<Rect>) -> Click {
        Click { at, when: Instant::now(), before }
    }

    #[test]
    fn a_click_in_the_focused_field_wants_the_keyboard() {
        let field = (100.0, 100.0, 200.0, 24.0);
        let now = Focused { rect: None, field: Some(field) };
        // Already focused (the keyboard was put away, the field clicked again).
        assert!(click_opens_keyboard(&click((150.0, 110.0), Some(field)), &now));
        // Newly focused by the click.
        assert!(click_opens_keyboard(&click((150.0, 110.0), None), &now));
    }

    #[test]
    fn a_click_elsewhere_leaves_the_keyboard_alone() {
        let field = (100.0, 100.0, 200.0, 24.0);
        let now = Focused { rect: None, field: Some(field) };
        // A toolbar button, while the field keeps the focus.
        assert!(!click_opens_keyboard(&click((500.0, 20.0), Some(field)), &now));
        // Nothing to type into.
        assert!(!click_opens_keyboard(&click((150.0, 110.0), None), &Focused::default()));
    }

    #[test]
    fn a_click_that_moves_the_focus_to_a_new_field_wants_the_keyboard() {
        // A "New message" button opening a window with the cursor in its field.
        let old = (100.0, 100.0, 200.0, 24.0);
        let new = Focused { rect: None, field: Some((400.0, 300.0, 300.0, 24.0)) };
        assert!(click_opens_keyboard(&click((20.0, 20.0), Some(old)), &new));
    }
}
