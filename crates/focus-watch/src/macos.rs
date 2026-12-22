//! macOS: what has the keyboard focus, read through the Accessibility API (the
//! same permission the host already needs to inject input).

use std::ffi::c_void;

use crate::{Focused, Rect};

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
    fn AXUIElementGetPid(el: AXUIElementRef, pid: *mut i32) -> i32;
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

/// The Mac's query. Rects are in global screen points (origin top left of the
/// main display), the coordinates Accessibility and `CGDisplay::bounds` share.
pub(crate) struct Query;

impl Query {
    pub(crate) fn new() -> Self {
        Query
    }

    pub(crate) fn focused(&mut self) -> Focused {
        focused()
    }
}

/// What has the focus now: nothing without Accessibility permission, with
/// nothing focused, or when the app doesn't say.
fn focused() -> Focused {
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
    let Some(app) = attr(system.0, "AXFocusedApplication") else {
        return Focused::default();
    };
    focused_in(app.0)
}

/// What has the focus in `app`, unless `app` is this one.
///
/// ⚠️ Never ask about our own window. For another app the question goes over to
/// its main thread; for this one macOS answers it right here, on the calling
/// thread, inside the window's accessibility code (AccessKit), which only the
/// main thread may touch. When both were in it at once it panicked and took the
/// host down mid-session (2026-12-22). So the app is looked up first and the
/// element asked of THAT app: asking the system-wide element instead could still
/// land on us if our window came to the front in between.
fn focused_in(app: AXUIElementRef) -> Focused {
    let mut pid = 0;
    if unsafe { AXUIElementGetPid(app, &mut pid) } != 0 || pid == std::process::id() as i32 {
        return Focused::default();
    }
    let Some(element) = attr(app, "AXFocusedUIElement") else {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hairline_caret_gets_some_width() {
        let r = CGRect { origin: CGPoint { x: 10.0, y: 20.0 }, size: CGSize { width: 0.0, height: 16.0 } };
        assert_eq!(caret(r), (10.0, 20.0, 2.0, 16.0));
    }

    /// Asking about this very process must stop at the pid check: it would run
    /// AccessKit off the main thread, which aborted the host.
    #[test]
    fn our_own_app_is_never_asked() {
        extern "C" {
            fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
        }
        let me = Owned(unsafe { AXUIElementCreateApplication(std::process::id() as i32) });
        let mut pid = 0;
        assert_eq!(unsafe { AXUIElementGetPid(me.0, &mut pid) }, 0);
        assert_eq!(pid, std::process::id() as i32);
        assert_eq!(focused_in(me.0), Focused::default());
    }

    /// Runs the real query, so it can't fail on a machine without the
    /// permission (it answers None there); it checks the FFI holds together.
    #[test]
    fn asking_does_not_crash() {
        let _ = focused();
    }
}
