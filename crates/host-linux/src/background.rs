//! The Linux half of keeping the host running with its window closed, for
//! devices with easy connect (host-ui's `background` has the why).
//!
//! - **Closing the window** minimises it instead, still serving, as on Windows.
//!   No tray icon: GNOME shows none without an extension. Closing it again
//!   while it waits minimised quits, so a desktop that closes every window at
//!   sign-out is not held up.
//! - **Signing in** starts it through an XDG autostart entry
//!   (`~/.config/autostart`), which GNOME, KDE, Xfce and the rest all read,
//!   with `--background`: it starts serving, minimised.
//! - **One copy at a time.** With the window out of sight, opening the app
//!   again is the natural way back to it, and a second copy would advertise
//!   itself as a second computer. The first copy listens on a socket in the
//!   session's runtime folder; a later one asks it to show its window and exits.
//!
//! ⚠️ A Wayland app may not raise its own window. There, the first copy asks
//! for attention, and the desktop decides what that looks like.

use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;

const AUTOSTART_FILE: &str = "universal-screens.desktop";
const SOCKET_FILE: &str = "universal-screens-host.sock";
/// What a second copy sends when the person, not sign-in, started it.
const SHOW: &[u8] = b"show";

/// The AppImage this runs from, or `None` for any other build, which must not
/// be started at every sign-in.
///
/// ⚠️ `APPIMAGE` alone proves nothing: a `cargo run` inside a terminal or editor
/// that is itself an AppImage inherits that app's. So this binary must also sit
/// inside the mounted image, `APPDIR`.
fn appimage() -> Option<PathBuf> {
    let image = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let mount = PathBuf::from(std::env::var_os("APPDIR")?).canonicalize().ok()?;
    let exe = std::env::current_exe().ok()?;
    (image.is_absolute() && exe.starts_with(mount)).then_some(image)
}

/// Start at sign-in, or stop doing so. Does nothing outside an AppImage.
/// Idempotent: called at every start and after every change, so a moved
/// AppImage re-points its entry.
///
/// # Errors
/// If the entry cannot be written or removed.
pub fn set_start_at_sign_in(enabled: bool) -> io::Result<()> {
    let (Some(image), Some(dir)) = (appimage(), autostart_dir()) else { return Ok(()) };
    write_entry(&dir.join(AUTOSTART_FILE), &image, enabled)
}

/// `$XDG_CONFIG_HOME/autostart`, or `~/.config/autostart`.
fn autostart_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
        .map(|p| p.join("autostart"))
}

fn write_entry(path: &Path, image: &Path, enabled: bool) -> io::Result<()> {
    if !enabled {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let entry = autostart_entry(&image.to_string_lossy())?;
    if let Ok(old) = std::fs::read_to_string(path) {
        // Switched off in the desktop's own start-up settings: leave it off.
        if old == entry || old.lines().any(|l| l.trim() == "Hidden=true") {
            return Ok(());
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, entry)
}

fn autostart_entry(image: &str) -> io::Result<String> {
    if image.chars().any(char::is_control) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "the AppImage's path has a control character in it"));
    }
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Universal Screens\n\
         Comment=Lets your easy connect devices reach this computer\n\
         Exec={} {}\nTerminal=false\n",
        exec_quote(image),
        extender_host_ui::BACKGROUND_ARG
    ))
}

/// Quote one `Exec` argument as the Desktop Entry Specification asks: in double
/// quotes with `"`, `` ` ``, `$` and `\` escaped, `%` doubled, and then every
/// backslash doubled again because the whole value is an escaped string.
fn exec_quote(arg: &str) -> String {
    let mut out = String::from("\"");
    for c in arg.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out.replace('\\', "\\\\")
}

/// Whether this is the only copy of the host window.
pub enum Claim {
    /// It is. Holds the socket later copies knock on, or `None` when the
    /// session has no runtime folder for one: better two copies than none.
    First(Option<UnixListener>),
    /// Another copy is running, and has been asked to show itself.
    AlreadyRunning,
}

/// Take the one place there is. `quietly` (a start at sign-in) does not ask a
/// running copy to show its window.
pub fn claim(quietly: bool) -> Claim {
    match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir()) {
        Some(dir) => claim_at(&dir.join(SOCKET_FILE), quietly),
        None => Claim::First(None),
    }
}

fn claim_at(path: &Path, quietly: bool) -> Claim {
    if let Ok(mut running) = UnixStream::connect(path) {
        if !quietly {
            let _ = running.write_all(SHOW);
        }
        return Claim::AlreadyRunning;
    }
    // Nobody answered: any file there was left by a copy that has gone.
    let _ = std::fs::remove_file(path);
    Claim::First(UnixListener::bind(path).ok())
}

/// Call `show` each time a later copy asks for the window, until the process ends.
pub fn on_second_copy(listener: UnixListener, show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        for knock in listener.incoming().flatten() {
            let _ = knock.set_read_timeout(Some(Duration::from_secs(1)));
            let mut asked = Vec::new();
            let _ = knock.take(SHOW.len() as u64).read_to_end(&mut asked);
            if asked == SHOW {
                show();
            }
        }
    });
}

/// Bring the window back. X11 raises it; Wayland only allows the request for
/// attention.
pub fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of this test's own.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("screens-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_entry_quotes_the_path_twice_over() {
        assert_eq!(exec_quote("/home/a/My Apps/S.AppImage"), r#""/home/a/My Apps/S.AppImage""#);
        assert_eq!(exec_quote(r#"/a$b"c`d\e%f"#), r#""/a\\$b\\"c\\`d\\\\e%%f""#);
        let entry = autostart_entry("/opt/S.AppImage").unwrap();
        assert!(entry.contains("\nExec=\"/opt/S.AppImage\" --background\n"), "{entry}");
        assert!(autostart_entry("/opt/S\nExec=rm").is_err());
    }

    #[test]
    fn the_entry_is_written_moved_and_removed() {
        let dir = folder("autostart");
        let path = dir.join("autostart").join(AUTOSTART_FILE);
        write_entry(&path, Path::new("/a/S.AppImage"), false).unwrap();
        write_entry(&path, Path::new("/a/S.AppImage"), true).unwrap();
        write_entry(&path, Path::new("/b/S.AppImage"), true).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"/b/S.AppImage\""));
        write_entry(&path, Path::new("/b/S.AppImage"), false).unwrap();
        assert!(!path.exists());

        std::fs::write(&path, "[Desktop Entry]\nHidden=true\n").unwrap();
        write_entry(&path, Path::new("/b/S.AppImage"), true).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("Hidden=true"), "the desktop's own off switch wins");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn this_build_is_not_an_appimage() {
        assert_eq!(appimage(), None);
    }

    #[test]
    fn a_second_copy_asks_the_first_to_show_unless_quiet() {
        let dir = folder("socket");
        let path = dir.join(SOCKET_FILE);
        // Left behind by a copy that crashed.
        drop(UnixListener::bind(&path).unwrap());
        let Claim::First(Some(listener)) = claim_at(&path, false) else { panic!("a stale socket blocked the first copy") };
        let (tx, rx) = std::sync::mpsc::channel();
        on_second_copy(listener, move || tx.send(()).unwrap());

        assert!(matches!(claim_at(&path, true), Claim::AlreadyRunning));
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "a quiet start shows nothing");
        assert!(matches!(claim_at(&path, false), Claim::AlreadyRunning));
        rx.recv_timeout(Duration::from_secs(5)).expect("asked to show");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
