//! Which key types a letter on this Mac's keyboard layout.
//!
//! A phone sends a shortcut as the letter it means: Cmd+A is the usage of "A".
//! Posting the key in the US position of that letter pressed Q on a French Mac,
//! so for a phone the key is looked up in the layout in use. A computer or a
//! browser sends the key that was physically pressed instead, and its position
//! is already right.
//!
//! macOS answers questions about the layout on the main thread only, and a
//! session runs on its own, so the main thread fills a table and the session
//! reads it. Without a table (the command-line host, whose main thread is busy
//! serving) keys go by position.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;

type Keys = HashMap<char, u16>;

struct Tables {
    /// What each key types on its own.
    plain: Keys,
    /// The same with Cmd held: Latin letters on a Russian or Greek layout, and
    /// QWERTY on "Dvorak – QWERTY ⌘".
    cmd: Keys,
}

static TABLES: Mutex<Option<Tables>> = Mutex::new(None);

/// The letters, digits and punctuation of a Mac keyboard (`kVK_ANSI_*`), whose
/// highest is the grave accent.
const LAST_CHARACTER_KEY: u16 = 0x32;

/// Read the layout in use, on the main thread, soon. Called as a session starts
/// and whenever a modifier goes down, so a layout changed meanwhile is noticed.
pub(crate) fn refresh() {
    extern "C" fn read(_: *mut c_void) {
        if let (Some(tables), Ok(mut slot)) = (read_layout(), TABLES.lock()) {
            *slot = Some(tables);
        }
    }
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, std::ptr::null_mut(), read) };
}

/// The key that types what the HID usage `code` stands for, or `None` to use
/// its position: a key that isn't a character, a character this layout has no
/// key of its own for (the digits on a French keyboard), or no table yet.
pub(crate) fn key_for(code: u32, cmd: bool, shift: bool) -> Option<u16> {
    let wanted = character(code, shift)?;
    let tables = TABLES.lock().ok()?;
    let tables = tables.as_ref()?;
    let keys = if cmd { &tables.cmd } else { &tables.plain };
    keys.get(&wanted).copied()
}

/// What a US key types on its own. With Shift, letters only: Shift gives a
/// letter's capital on every layout, but another character for the rest.
fn character(code: u32, shift: bool) -> Option<char> {
    match code {
        0x04..=0x1D => char::from_u32('a' as u32 + code - 0x04),
        _ if shift => None,
        0x2D => Some('-'),
        0x2E => Some('='),
        0x2F => Some('['),
        0x30 => Some(']'),
        0x33 => Some(';'),
        0x34 => Some('\''),
        0x36 => Some(','),
        0x37 => Some('.'),
        0x38 => Some('/'),
        _ => None,
    }
}

/// Every key's character. The first key wins where two type the same.
fn table(types: impl Fn(u16) -> Option<char>) -> Keys {
    let mut keys = Keys::new();
    for key in 0..=LAST_CHARACTER_KEY {
        if let Some(c) = types(key) {
            keys.entry(c).or_insert(key);
        }
    }
    keys
}

/// Main thread only.
fn read_layout() -> Option<Tables> {
    /// Carbon's `cmdKey`, as `UCKeyTranslate` wants it (`>> 8`).
    const CMD: u32 = 1;
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let tables = if data.is_null() {
            None
        } else {
            let layout = CFDataGetBytePtr(data);
            let keyboard = u32::from(LMGetKbdType());
            Some(Tables {
                plain: table(|key| translate(layout, key, 0, keyboard)),
                cmd: table(|key| translate(layout, key, CMD, keyboard)),
            })
        };
        CFRelease(source);
        tables
    }
}

/// The one character `key` types, if it types exactly one.
unsafe fn translate(layout: *const u8, key: u16, modifiers: u32, keyboard: u32) -> Option<char> {
    const KEY_DOWN: u16 = 0;
    const NO_DEAD_KEYS: u32 = 1;
    let mut dead = 0u32;
    let mut len = 0usize;
    let mut text = [0u16; 4];
    let status = unsafe {
        UCKeyTranslate(
            layout, key, KEY_DOWN, modifiers, keyboard, NO_DEAD_KEYS, &mut dead, text.len(), &mut len,
            text.as_mut_ptr(),
        )
    };
    if status != 0 || len != 1 {
        return None;
    }
    char::from_u32(u32::from(text[0])).filter(|c| !c.is_control())
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
    fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        key: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        max: usize,
        len: *mut usize,
        text: *mut u16,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    fn CFRelease(object: *const c_void);
}

extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys a French layout moves, as macOS reports them.
    fn french(key: u16) -> Option<char> {
        Some(match key {
            0 => 'q',     // where a US keyboard has A
            12 => 'a',    // Q
            13 => 'z',    // W
            6 => 'w',     // Z
            46 => ',',    // M
            41 => 'm',    // ;
            8 => 'c',
            47 => ':',    // .
            _ => return None,
        })
    }

    #[test]
    fn a_shortcut_goes_by_letter_on_the_layout_in_use() {
        assert_eq!(key_for(0x04, true, false), None, "by position until the layout is read");
        *TABLES.lock().unwrap() = Some(Tables { plain: Keys::new(), cmd: table(french) });

        assert_eq!(key_for(0x04, true, false), Some(12), "Cmd+A is where the US keyboard has Q");
        assert_eq!(key_for(0x1D, true, true), Some(13), "Cmd+Shift+Z, redo");
        assert_eq!(key_for(0x06, true, false), Some(8), "Cmd+C has not moved");
        assert_eq!(key_for(0x36, true, false), Some(46), "a comma is on the US M");
        assert_eq!(key_for(0x36, true, true), None, "Shift and a comma is another character");
        assert_eq!(key_for(0x37, true, false), None, "a full stop has no key of its own");
        assert_eq!(key_for(0x1E, true, false), None, "digits go by position");
        assert_eq!(key_for(0x50, true, false), None, "an arrow is not a character");
        assert_eq!(key_for(0x04, false, false), None, "without Cmd the other table is used");
        *TABLES.lock().unwrap() = None;
    }
}
