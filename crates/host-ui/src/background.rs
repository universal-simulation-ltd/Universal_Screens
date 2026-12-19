//! Keeping the host reachable with its window closed, for devices with easy
//! connect (2026-12-17).
//!
//! Easy connect lets your own phone connect without the code "at any time", so
//! the host has to be there when it does. On Windows and macOS, once any device
//! has easy connect:
//!
//! - **closing the window keeps the host running** (Windows: in the system
//!   minimised to the taskbar; macOS: in the Dock), still serving on the same port and still
//!   advertised to Nearby; and
//! - **it starts, with no window, when you sign in to the computer.**
//!
//! Both can be switched off here, and neither happens while no device has easy
//! connect: then closing the window quits, as it always did. The switches are
//! worded as the exception ("Quit when…", "Don't start…") so that, like the
//! host's "Don't connect automatically", they are unticked by default.
//!
//! The platform halves (the taskbar, the Dock, the sign-in start) live in each host.
//! The Linux host does neither yet: its window is the host, as before.

use eframe::egui;
use serde::{Deserialize, Serialize};

/// The argument a sign-in start passes: start serving with no window.
pub const BACKGROUND_ARG: &str = "--background";

/// The eframe storage key for [`BackgroundPrefs`].
pub const BACKGROUND_KEY: &str = "background";

/// Whether this run was started at sign-in, to sit in the background.
#[must_use]
pub fn started_in_background() -> bool {
    std::env::args().skip(1).any(|a| a == BACKGROUND_ARG)
}

/// The two exceptions a person can choose. Both `false` by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundPrefs {
    /// Closing the window quits, even with easy connect in use.
    #[serde(default)]
    pub quit_on_close: bool,
    /// Don't start at sign-in, even with easy connect in use.
    #[serde(default)]
    pub no_sign_in_start: bool,
}

impl BackgroundPrefs {
    /// Whether closing the window should leave the host running, given whether
    /// any device has easy connect.
    #[must_use]
    pub fn keep_running(self, easy_connect: bool) -> bool {
        easy_connect && !self.quit_on_close
    }

    /// Whether the host should start at sign-in, given the same.
    #[must_use]
    pub fn start_at_sign_in(self, easy_connect: bool) -> bool {
        easy_connect && !self.no_sign_in_start
    }

    /// The two switches, for the Paired devices menu. `place` says where the
    /// host waits (`"on the taskbar"`, `"in the Dock"`). Shown only while a
    /// device has easy connect, since they do nothing otherwise. Returns
    /// whether either changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, easy_connect: bool, place: &str) -> bool {
        if !easy_connect {
            return false;
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new("When the window is closed").strong());
        ui.small(format!(
            "So easy connect works at any time, Universal Screens keeps running {place} \
             when you close this window, and starts when you sign in to this computer."
        ));
        ui.add_space(4.0);
        let mut changed = crate::look::tick(ui, &mut self.quit_on_close, "Quit when this window is closed").changed();
        changed |= crate::look::tick(ui, &mut self.no_sign_in_start, "Don't start when I sign in").changed();
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_runs_in_the_background_without_easy_connect() {
        let prefs = BackgroundPrefs::default();
        assert!(!prefs.keep_running(false));
        assert!(!prefs.start_at_sign_in(false));
        assert!(prefs.keep_running(true), "on by default once a device has easy connect");
        assert!(prefs.start_at_sign_in(true));
    }

    #[test]
    fn each_switch_turns_off_only_its_own_half() {
        let quit = BackgroundPrefs { quit_on_close: true, ..Default::default() };
        assert!(!quit.keep_running(true));
        assert!(quit.start_at_sign_in(true));
        let no_start = BackgroundPrefs { no_sign_in_start: true, ..Default::default() };
        assert!(no_start.keep_running(true));
        assert!(!no_start.start_at_sign_in(true));
    }
}
