//! Keep the display awake while a phone or tablet is connected (James,
//! 2026-12-18: "And Linux", after the macOS and Windows hosts' `awake.rs`).
//!
//! A host being driven from a phone gets no local input, so the desktop decides
//! it is idle, blanks the screen and locks it; the phone then sees black. One
//! [`Awake`] is held per session, as a child process that holds an inhibitor
//! for as long as it runs and is killed on drop:
//!
//! - `gnome-session-inhibit --inhibit idle:suspend` where it exists: GNOME's
//!   blanking and lock answer to the session manager, not to logind.
//! - otherwise `systemd-inhibit --what=idle:sleep` (KDE and others honour
//!   logind's idle inhibitor).
//!
//! On connect, `xset dpms force on` wakes an X11 display that has already gone
//! off (best effort; it does nothing under Wayland). It cannot unlock a locked
//! session. Every step is best effort: a desktop with none of these tools just
//! carries on as before.

use std::process::{Child, Command, Stdio};

pub(crate) struct Awake {
    child: Option<Child>,
}

/// The inhibitor commands to try, in order. Each holds while its `cat` runs,
/// and `cat` ends when [`Awake`] closes its stdin, so nothing is left behind
/// (killing the inhibitor instead would orphan its child).
pub(crate) const INHIBITORS: &[&[&str]] = &[
    &[
        "gnome-session-inhibit",
        "--inhibit",
        "idle:suspend",
        "--reason",
        "A device is connected to Universal Screens",
        "cat",
    ],
    &[
        "systemd-inhibit",
        "--what=idle:sleep",
        "--who=Universal Screens",
        "--why=A device is connected",
        "cat",
    ],
];

fn quiet(args: &[&str], stdin: Stdio) -> std::io::Result<Child> {
    Command::new(args[0])
        .args(&args[1..])
        .stdin(stdin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

impl Awake {
    pub(crate) fn hold() -> Awake {
        if let Ok(mut c) = quiet(&["xset", "dpms", "force", "on"], Stdio::null()) {
            let _ = c.wait();
        }
        let child = INHIBITORS.iter().find_map(|args| start(args));
        if child.is_none() {
            eprintln!("could not keep the display awake (no gnome-session-inhibit or systemd-inhibit)");
        }
        Awake { child }
    }
}

/// Start one inhibitor, and keep it only if it is still running a moment
/// later: `gnome-session-inhibit` outside a GNOME session starts and then
/// exits, and the next one should be tried.
fn start(args: &[&str]) -> Option<Child> {
    let mut child = quiet(args, Stdio::piped()).ok()?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    match child.try_wait() {
        Ok(None) => Some(child),
        _ => None,
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            // Closing stdin ends `cat`, which ends the inhibitor.
            drop(child.stdin.take());
            for _ in 0..20 {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Held while the Awake lives, and gone (with its child) once dropped.
    /// Uses systemd-inhibit only when present; otherwise checks nothing.
    #[test]
    fn holds_and_releases() {
        let awake = Awake::hold();
        let Some(pid) = awake.child.as_ref().map(|c| c.id()) else {
            eprintln!("no inhibitor on this machine: nothing to check");
            return;
        };
        assert!(std::path::Path::new(&format!("/proc/{pid}")).exists());
        drop(awake);
        let gone = !std::path::Path::new(&format!("/proc/{pid}")).exists()
            || std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .map(|s| s.contains(") Z "))
                .unwrap_or(true);
        assert!(gone, "inhibitor {pid} still running after drop");
        let cats = std::process::Command::new("pgrep").args(["-P", &pid.to_string()]).output();
        if let Ok(out) = cats {
            assert!(out.stdout.is_empty(), "child of {pid} left behind");
        }
    }
}
