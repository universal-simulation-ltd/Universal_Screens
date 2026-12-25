//! Which key types a character on the keyboard layout in use, asked of the X
//! server.
//!
//! uinput presses keys, not characters, and the desktop applies its layout
//! afterwards. Going by US positions, a phone's Ctrl+A pressed Q on a French
//! computer and its typed text came out scrambled. With an X server (XWayland
//! included, which is given the desktop's own layout) the key is looked up
//! instead; without one, [`crate::inject`] goes by US positions as before.

use std::collections::HashMap;

use evdev::KeyCode;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;

/// An X keycode is the kernel's plus this.
const X_OFFSET: u16 = 8;

/// Each character's key, and whether it needs Shift.
#[derive(Debug, Default, PartialEq)]
pub struct Layout(HashMap<char, (KeyCode, bool)>);

impl Layout {
    /// The layout in use now, or `None` with no X server to ask. `usable` says
    /// which keys the virtual keyboard has.
    pub fn read(usable: impl Fn(KeyCode) -> bool) -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let setup = conn.setup();
        let (first, last) = (setup.min_keycode, setup.max_keycode);
        let map = conn.get_keyboard_mapping(first, last - first + 1).ok()?.reply().ok()?;
        // With two layouts set up, bits 13 and 14 say which one is on.
        let root = setup.roots.get(screen)?.root;
        let state = u16::from(conn.query_pointer(root).ok()?.reply().ok()?.mask);
        let group = usize::from(state >> 13 & 3);
        Self::from_mapping(first, map.keysyms_per_keycode.into(), &map.keysyms, group, usable)
    }

    /// `keysyms` is the core protocol's table: `per_key` columns a key, of which
    /// the first four are the first layout plain and shifted, then the second.
    fn from_mapping(
        first: u8,
        per_key: usize,
        keysyms: &[u32],
        group: usize,
        usable: impl Fn(KeyCode) -> bool,
    ) -> Option<Self> {
        let plain = group * 2;
        if group > 1 || per_key < plain + 2 {
            return None;
        }
        let rows = || {
            keysyms.chunks_exact(per_key).enumerate().filter_map(|(i, row)| {
                let key = KeyCode((u16::from(first) + i as u16).checked_sub(X_OFFSET)?);
                usable(key).then_some((key, &row[plain..plain + 2]))
            })
        };
        let mut keys = HashMap::new();
        // Plain first, so a character with a key of its own never takes Shift.
        for shift in [false, true] {
            for (key, row) in rows() {
                let c = match (character(row[0]), character(row[1])) {
                    (c, _) if !shift => c,
                    // A letter may be listed once, its capital left out.
                    (Some(c), None) if row[1] == 0 && c.is_lowercase() => c.to_uppercase().next(),
                    (_, c) => c,
                };
                if let Some(c) = c {
                    keys.entry(c).or_insert((key, shift));
                }
            }
        }
        // A layout with no Latin letters is typed with another one switched in.
        // Its table is no use for a shortcut, so go by position.
        keys.contains_key(&'a').then_some(Self(keys))
    }

    /// The key that types `c`, and whether it needs Shift.
    pub fn key_for(&self, c: char) -> Option<(KeyCode, bool)> {
        self.0.get(&c).copied()
    }
}

/// The character a keysym stands for. Dead keys and the rest have none.
fn character(keysym: u32) -> Option<char> {
    match keysym {
        0x20..=0x7E | 0xA0..=0xFF => char::from_u32(keysym),
        0x0100_0100..=0x0110_FFFF => char::from_u32(keysym - 0x0100_0000),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two layouts, French then US, for the keys that hold A, Q and 2.
    const KEYS: [u32; 12] = [
        0x71, 0x51, 0x61, 0x41, // KEY_A: q Q, a A
        0x61, 0, 0x71, 0x51, // KEY_Q: a (capital left out), q Q
        0xE9, 0x32, 0x32, 0x40, // KEY_2: é 2, 2 @
    ];

    fn layout(group: usize) -> Option<Layout> {
        // The three keys are not next to each other, so read them one at a time.
        let mut all = HashMap::new();
        for (key, row) in [KeyCode::KEY_A, KeyCode::KEY_Q, KeyCode::KEY_2].iter().zip(KEYS.chunks(4)) {
            // An `a` on a key of its own keeps each single row a Latin layout.
            let rows = [row, &[0x61, 0x41, 0x61, 0x41]].concat();
            let one = Layout::from_mapping((key.0 + X_OFFSET) as u8, 4, &rows, group, |k| k == *key || k.0 == key.0 + 1)?;
            for (c, found) in one.0 {
                if found.0 == *key {
                    all.insert(c, found);
                }
            }
        }
        Some(Layout(all))
    }

    #[test]
    fn characters_are_found_where_the_layout_has_them() {
        let french = layout(0).unwrap();
        assert_eq!(french.key_for('a'), Some((KeyCode::KEY_Q, false)));
        assert_eq!(french.key_for('A'), Some((KeyCode::KEY_Q, true)), "a capital left out is worked out");
        assert_eq!(french.key_for('é'), Some((KeyCode::KEY_2, false)));
        assert_eq!(french.key_for('2'), Some((KeyCode::KEY_2, true)));
        assert_eq!(french.key_for('@'), None);

        let us = layout(1).unwrap();
        assert_eq!(us.key_for('a'), Some((KeyCode::KEY_A, false)));
        assert_eq!(us.key_for('2'), Some((KeyCode::KEY_2, false)));
    }

    #[test]
    fn a_layout_it_cannot_use_is_left_alone() {
        let any = |_| true;
        assert_eq!(Layout::from_mapping(38, 4, &KEYS, 2, any), None, "a third layout");
        assert_eq!(Layout::from_mapping(38, 2, &KEYS, 1, any), None, "no second layout in the table");
        // ф Ф, and nothing Latin.
        assert_eq!(Layout::from_mapping(38, 2, &[0x6C6, 0x6E6], 0, any), None);
    }

    #[test]
    fn a_dead_key_is_not_a_character() {
        assert_eq!(character(0xFE52), None);
        assert_eq!(character(0x0100_20AC), Some('€'));
        assert_eq!(character(0xE9), Some('é'));
    }
}
