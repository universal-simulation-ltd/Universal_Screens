//! Windows: what has the keyboard focus, read through UI Automation. Rects are
//! in screen pixels, the same space `GetCursorPos` and `GetSystemMetrics`
//! answer in for this process (the host's DPI awareness applies to all three).

use windows::core::Interface;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationValuePattern,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_ValuePatternId,
};

use crate::{Focused, Rect};

pub(crate) struct Query {
    uia: Option<IUIAutomation>,
}

impl Query {
    pub(crate) fn new() -> Self {
        // UI Automation is COM: set it up on this (the watcher's) thread. An
        // error here (already set up another way) still leaves COM usable.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let uia: Option<IUIAutomation> =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        if let Some(two) = uia.as_ref().and_then(|u| u.cast::<IUIAutomation2>().ok()) {
            // A hung app would otherwise hold the query for seconds.
            unsafe {
                let _ = two.SetConnectionTimeout(500);
                let _ = two.SetTransactionTimeout(500);
            }
        }
        Self { uia }
    }

    pub(crate) fn focused(&mut self) -> Focused {
        let Some(uia) = &self.uia else { return Focused::default() };
        let Ok(element) = (unsafe { uia.GetFocusedElement() }) else { return Focused::default() };
        let Some(frame) = frame(&element) else { return Focused::default() };
        let field = is_text_input(&element).then_some(frame);
        // UI Automation's caret needs a text range per query; the field's frame
        // does for zooming to it. A whole document says nothing, as on the Mac.
        let rect = (frame.3 < 400.0).then_some(frame);
        Focused { rect, field }
    }
}

fn frame(element: &IUIAutomationElement) -> Option<Rect> {
    let r = unsafe { element.CurrentBoundingRectangle() }.ok()?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    (w > 0 && h > 0).then_some((f64::from(r.left), f64::from(r.top), f64::from(w), f64::from(h)))
}

/// Somewhere to type: an edit box, or an editable document (Word's page, a
/// rich editor). A web page's body is a document too, but read only, so a
/// click on a page doesn't bring the keyboard up.
fn is_text_input(element: &IUIAutomationElement) -> bool {
    let Ok(kind) = (unsafe { element.CurrentControlType() }) else { return false };
    if kind == UIA_EditControlTypeId {
        return !read_only(element).unwrap_or(false);
    }
    kind == UIA_DocumentControlTypeId && read_only(element) == Some(false)
}

/// The element's read-only flag, where it has a value to say it with.
fn read_only(element: &IUIAutomationElement) -> Option<bool> {
    let value: IUIAutomationValuePattern =
        unsafe { element.GetCurrentPatternAs(UIA_ValuePatternId) }.ok()?;
    unsafe { value.CurrentIsReadOnly() }.ok().map(|b| b.as_bool())
}
