//! A small log of sessions, so a dropped connection can be explained later.
//!
//! Started from the Finder, the Start menu or a desktop launcher, a host's
//! prints go nowhere: on 2026-12-22 a phone dropped mid-session and nothing on
//! the Mac could say why. This keeps when each session started and ended, and
//! what ended it, in one text file on this computer. It is never sent anywhere.
//!
//! ⚠️ **What must never go in:** the PIN, anything typed, clipboard or screen
//! content. Lines hold the peer's address, its platform, and error text.
//!
//! The file is `UniversalScreens/host-log.txt` in the OS's local data folder
//! (macOS `~/Library/Application Support`, Windows `%LOCALAPPDATA%`, Linux
//! `~/.local/share`). At [`MAX_BYTES`] it becomes `host-log.old.txt`, replacing
//! the one before, so the two together never pass twice that.
//!
//! Nothing is written until [`start`], so tests never touch the real file.

use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use extender_protocol::{self as protocol, Input};
use extender_transport::Conn;

const FILE: &str = "host-log.txt";
const OLD_FILE: &str = "host-log.old.txt";
const MAX_BYTES: u64 = 256 * 1024;

static LOG: OnceLock<Mutex<PathBuf>> = OnceLock::new();

/// Begin logging, once per launch; later calls do nothing. `version` is the
/// host's own.
pub fn start(version: &str) {
    if LOG.get().is_some() {
        return;
    }
    let Some(dir) = dirs::data_local_dir().map(|d| d.join("UniversalScreens")) else { return };
    if fs::create_dir_all(&dir).is_ok() && LOG.set(Mutex::new(dir)).is_ok() {
        line(format_args!("--- Universal Screens {} started", crate::short_version(version)));
    }
}

/// Add one line. A log that can't be written must never disturb a session, so
/// failures are ignored.
pub fn line(text: impl Display) {
    let Some(dir) = LOG.get().and_then(|l| l.lock().ok()) else { return };
    let _ = append(&dir, SystemTime::now(), &text.to_string(), MAX_BYTES);
}

/// [`line`], and to the console as well.
pub fn warn(text: impl Display) {
    eprintln!("{text}");
    line(text);
}

/// Read the client's next input, or `None` once the connection has ended, with
/// the reason logged.
pub fn next_input(conn: &mut Conn) -> Option<Input> {
    match protocol::read_framed::<_, Input>(conn) {
        Ok(input) => Some(input),
        Err(e) => {
            input_ended(&e);
            None
        }
    }
}

/// Log why reading from the client stopped.
pub fn input_ended(e: &io::Error) {
    line(format_args!("reading from the device ended: {}", reason(e)));
}

/// Log why sending the picture stopped.
pub fn video_ended(e: &io::Error) {
    line(format_args!("sending the picture ended: {}", reason(e)));
}

/// An I/O error in words, with the raw one after it.
fn reason(e: &io::Error) -> String {
    use io::ErrorKind as K;
    let words = match e.kind() {
        K::UnexpectedEof => "the connection was closed",
        K::ConnectionReset | K::ConnectionAborted | K::BrokenPipe => "the connection was cut off",
        K::TimedOut | K::WouldBlock => "the device stopped answering",
        K::HostUnreachable | K::NetworkUnreachable | K::NetworkDown => "the network went away",
        _ => "error",
    };
    format!("{words} ({e})")
}

fn append(dir: &Path, now: SystemTime, text: &str, max: u64) -> io::Result<()> {
    let path = dir.join(FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= max) {
        fs::rename(&path, dir.join(OLD_FILE))?;
    }
    let mut file: File = OpenOptions::new().create(true).append(true).open(path)?;
    // One event, one line: error text from elsewhere may hold line breaks.
    let text = text.replace(['\r', '\n'], " ");
    file.write_all(format!("{} {text}\n", timestamp(now)).as_bytes())
}

/// `2026-12-22 17:41:03Z`. UTC, by hand, to save a date crate for one line.
fn timestamp(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days to a calendar date, counting years from March so that the leap day
    // comes last (Howard Hinnant's civil_from_days, for dates after 1970).
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("us-log-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn timestamps_are_calendar_dates() {
        assert_eq!(timestamp(at(0)), "1970-01-01 00:00:00Z");
        assert_eq!(timestamp(at(951_782_400)), "2000-02-29 00:00:00Z");
        assert_eq!(timestamp(at(1_709_251_199)), "2024-02-29 23:59:59Z");
        assert_eq!(timestamp(at(1_735_689_600)), "2025-01-01 00:00:00Z");
    }

    #[test]
    fn each_event_is_one_line() {
        let dir = temp_dir("lines");
        append(&dir, at(0), "one\r\ntwo", MAX_BYTES).unwrap();
        append(&dir, at(1), "three", MAX_BYTES).unwrap();
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(text, "1970-01-01 00:00:00Z one  two\n1970-01-01 00:00:01Z three\n");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_full_log_starts_again_and_keeps_only_the_one_before() {
        let dir = temp_dir("rotate");
        for i in 0..100 {
            append(&dir, at(i), "a line of some length", 200).unwrap();
        }
        let size = |f| fs::metadata(dir.join(f)).unwrap().len();
        assert!(size(FILE) < 250 && size(OLD_FILE) < 250);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_hang_up_and_a_vanished_device_read_differently() {
        assert!(reason(&io::ErrorKind::UnexpectedEof.into()).starts_with("the connection was closed"));
        assert!(reason(&io::ErrorKind::TimedOut.into()).starts_with("the device stopped answering"));
    }
}
