//! Where typing lands on a host's screen, and whether a click from a phone has
//! just put the cursor in a text field.
//!
//! A phone in Remote control is sent `Message::Focus` (so, with its keyboard
//! covering half the picture, it can zoom to the field it is typing into) and
//! `Message::OpenKeyboard` (so its keyboard comes up when a tap clicks into a
//! text field, as tapping a field on the phone itself does). James, 2026-12-20:
//! "When I open the keyboard I would like the screen to focus on the input
//! field", then "can clicking a text input field auto open osk", then "do all"
//! (every desktop host).
//!
//! The deciding is the same everywhere and lives here; each OS supplies only
//! what has the focus, whether it is somewhere to type, and its frame:
//! Accessibility on macOS, UI Automation on Windows, AT-SPI on Linux.
//!
//! Queried on its own thread ([`Watcher`]): an app that is slow to answer can
//! hold a query for a moment, and a host's stream writer must never wait on it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use self::windows as platform;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform {
    /// No host runs here: nothing is ever focused.
    pub(crate) struct Query;
    impl Query {
        pub(crate) fn new() -> Self {
            Query
        }
        pub(crate) fn focused(&mut self) -> crate::Focused {
            crate::Focused::default()
        }
    }
}

/// A rectangle `(x, y, width, height)` in the host's global screen
/// coordinates: the ones its pointer and its display bounds use.
pub type Rect = (f64, f64, f64, f64);

/// What has the keyboard focus.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Focused {
    /// Where typing lands: the text cursor where the OS says, else the focused
    /// control's frame (when it is a sensible size).
    pub rect: Option<Rect>,
    /// The frame of the focused element when it is somewhere to type text.
    pub field: Option<Rect>,
}

/// Asks once, on this thread. For a test or a one-off; a session uses a
/// [`Watcher`].
pub fn focused() -> Focused {
    platform::Query::new().focused()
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
/// after which a text field has the focus that didn't before. A click
/// elsewhere while a field keeps the focus (a toolbar button) is neither.
fn click_opens_keyboard(click: &Click, now: &Focused) -> bool {
    let Some(f) = now.field else { return false };
    let pad = 6.0;
    let (x, y) = click.at;
    let inside = x >= f.0 - pad && x <= f.0 + f.2 + pad && y >= f.1 - pad && y <= f.1 + f.3 + pad;
    inside || click.before != Some(f)
}

/// Queries what has the focus on its own thread while a session lasts: every
/// quarter second, and faster for a moment after a click. The stream writer
/// reads [`Watcher::latest`] (for `Message::Focus`) and
/// [`Watcher::take_keyboard_request`] (for `Message::OpenKeyboard`); the input
/// reader calls [`Watcher::clicked`]. Stops when dropped.
pub struct Watcher {
    latest: Arc<Mutex<Focused>>,
    click: Arc<Mutex<Option<Click>>>,
    wants_keyboard: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Watcher {
    pub fn start() -> Self {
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
                    // Made on this thread: Windows' UI Automation belongs to
                    // the thread that set COM up.
                    let mut query = platform::Query::new();
                    while !stop.load(Ordering::Relaxed) {
                        let now = query.focused();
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

    /// Where typing lands, as last seen.
    pub fn latest(&self) -> Option<Rect> {
        self.latest.lock().ok().and_then(|r| r.rect)
    }

    /// Everything last seen: where typing lands and the text field, if any.
    pub fn latest_focused(&self) -> Focused {
        self.latest.lock().map(|f| *f).unwrap_or_default()
    }

    /// The phone clicked at `at` (global screen coordinates): watch whether
    /// that puts the cursor in a text field.
    pub fn clicked(&self, at: (f64, f64)) {
        let before = self.latest.lock().ok().and_then(|f| f.field);
        if let Ok(mut pending) = self.click.lock() {
            *pending = Some(Click { at, when: Instant::now(), before });
        }
    }

    /// Whether a click has put the cursor in a text field since last asked.
    pub fn take_keyboard_request(&self) -> bool {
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

    /// Against a live desktop: a GTK window whose text field takes the focus a
    /// couple of seconds in (scripts/test-linux-atspi.sh sets it up in a
    /// container). Ignored elsewhere: it needs an accessibility bus.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn atspi_follows_a_focused_text_field() {
        let w = Watcher::start();
        let deadline = Instant::now() + Duration::from_secs(15);
        let field = loop {
            if let Some(f) = w.latest_focused().field {
                break f;
            }
            assert!(Instant::now() < deadline, "no focused text field seen: {:?}", w.latest_focused());
            thread::sleep(Duration::from_millis(100));
        };
        println!("focused text field at {field:?}, typing at {:?}", w.latest());
        w.clicked((field.0 + field.2 / 2.0, field.1 + field.3 / 2.0));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !w.take_keyboard_request() {
            assert!(Instant::now() < deadline, "a click in the field never asked for the keyboard");
            thread::sleep(Duration::from_millis(50));
        }
        // A click well away from it, while it keeps the focus, doesn't ask.
        w.clicked((field.0 + field.2 + 300.0, field.1 + field.3 + 300.0));
        thread::sleep(Duration::from_millis(1500));
        assert!(!w.take_keyboard_request(), "a click elsewhere asked for the keyboard");
    }

    #[test]
    fn a_watcher_starts_and_stops() {
        let w = Watcher::start();
        w.clicked((1.0, 1.0));
        let _ = (w.latest(), w.take_keyboard_request());
        drop(w);
    }
}
