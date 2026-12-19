//! Keep the PC's display awake while a phone or tablet is connected (James,
//! 2026-12-18: "Do the same for the Windows host", after the macOS host's
//! `awake.rs`).
//!
//! A host being driven from a phone gets no local input, so Windows decides it
//! is idle, turns the display off and, with a lock-on-wake policy, locks it;
//! the phone then sees black. One [`Awake`] is held per session.
//! `SetThreadExecutionState` is per THREAD: the session is served on the accept
//! loop's thread from start to end, so the hold and the release in `Drop` land
//! on the same thread. A connect also wakes a display that has already gone
//! off (a zero-distance mouse move). It cannot unlock a locked PC.

use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT,
};

pub(crate) struct Awake;

impl Awake {
    pub(crate) fn hold() -> Awake {
        // SAFETY: a plain flags call with no pointers.
        let previous = unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
        };
        if previous.0 == 0 {
            eprintln!("could not keep the display awake (SetThreadExecutionState failed)");
        }
        // Counts as user input, so a display that is already off comes back.
        let wake = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 },
            },
        };
        // SAFETY: one fully initialised INPUT, with its own size.
        unsafe { SendInput(&[wake], std::mem::size_of::<INPUT>() as i32) };
        Awake
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: as above. ES_CONTINUOUS alone clears this thread's request.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
