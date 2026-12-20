//! Where typing would land on the Mac: the text cursor of the focused field,
//! else the focused control, read through the Accessibility API (the same
//! permission the host already needs to inject input). Sent to a phone as
//! `Message::Focus` so that, with its keyboard covering half the picture, it
//! can zoom to the field it is typing into (James, 2026-12-20: "when I open the
//! keyboard I would like the screen to focus on the input field it will type
//! into so that it doesn't go behind the osk").
//!
//! Polled on its own thread (`Watcher`): an app that is slow to answer
//! Accessibility can hold a query for up to the messaging timeout, and the
//! stream writer must never wait on that.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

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

/// The text cursor (or selection) of the focused element, else the element's
/// own frame; `None` without Accessibility permission, with nothing focused, or
/// when the app doesn't say.
pub(crate) fn focused_rect() -> Option<Rect> {
    if !unsafe { AXIsProcessTrusted() } {
        return None;
    }
    let system = Owned(unsafe { AXUIElementCreateSystemWide() });
    if system.0.is_null() {
        return None;
    }
    // An app that is busy (or hung) would otherwise hold this thread for six
    // seconds, the system default.
    unsafe { AXUIElementSetMessagingTimeout(system.0, 0.25) };
    let element = attr(system.0, "AXFocusedUIElement")?;

    // The caret: the bounds of the selected range (zero length when nothing
    // is selected). Most text fields, browsers and editors answer this.
    if let Some(range) = attr(element.0, "AXSelectedTextRange") {
        let key = cfstr("AXBoundsForRange");
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyParameterizedAttributeValue(element.0, key.0, range.0, &mut out) };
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
    let pos = value::<CGPoint>(&attr(element.0, "AXPosition")?, K_AX_VALUE_CGPOINT)?;
    let size = value::<CGSize>(&attr(element.0, "AXSize")?, K_AX_VALUE_CGSIZE)?;
    (size.width > 0.0 && size.height > 0.0 && size.height < 400.0)
        .then_some((pos.x, pos.y, size.width, size.height))
}

/// A caret is a hairline: give it some width, so a phone zooming to it has a
/// rectangle to centre rather than a line.
fn caret(r: CGRect) -> Rect {
    let w = r.size.width.max(2.0);
    (r.origin.x, r.origin.y, w, r.size.height)
}

/// Polls [`focused_rect`] every quarter second on its own thread while the
/// session lasts. The stream writer reads [`Watcher::latest`] and sends a
/// `Message::Focus` when it changes.
pub(crate) struct Watcher {
    latest: Arc<Mutex<Option<Rect>>>,
    stop: Arc<AtomicBool>,
}

impl Watcher {
    pub(crate) fn start() -> Self {
        let latest = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        {
            let (latest, stop) = (latest.clone(), stop.clone());
            thread::Builder::new()
                .name("focus-watch".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        let now = focused_rect();
                        if let Ok(mut slot) = latest.lock() {
                            *slot = now;
                        }
                        thread::sleep(Duration::from_millis(250));
                    }
                })
                .ok();
        }
        Self { latest, stop }
    }

    pub(crate) fn latest(&self) -> Option<Rect> {
        self.latest.lock().ok().and_then(|r| *r)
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
        let _ = focused_rect();
    }
}
