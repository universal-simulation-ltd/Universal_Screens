//! Keep the Mac's display awake while a phone or tablet is connected (James,
//! 2026-12-18: "keep it awake while connected").
//!
//! Without it the display slept mid-session, the Mac then locked, and macOS
//! gives no app a picture of a locked screen, so the phone showed black. One
//! [`Awake`] is held per session: `caffeinate -d -i` keeps the display (and
//! the Mac) awake until it is dropped, and `-w` ends it if the host itself
//! exits, crash included. A connect also wakes a display that has already gone
//! to sleep (`caffeinate -u`). It cannot unlock a Mac that is already locked.

use std::process::{Child, Command, Stdio};

pub(crate) struct Awake {
    child: Option<Child>,
}

impl Awake {
    pub(crate) fn hold() -> Awake {
        let _ = Command::new("/usr/bin/caffeinate")
            .args(["-u", "-t", "2"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let child = Command::new("/usr/bin/caffeinate")
            .args(["-d", "-i", "-w", &std::process::id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| eprintln!("could not keep the display awake: {e}"))
            .ok();
        Awake { child }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
