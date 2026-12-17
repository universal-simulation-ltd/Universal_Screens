//! The macOS half of keeping the host running with its window closed, for
//! devices with easy connect (host-ui's `background` has the why).
//!
//! - **Closing the window** hides it and then hides the app (`NSApp.hide`), so
//!   it waits in the Dock with its running dot, still serving. **Clicking the
//!   Dock icon** (or opening the app again from Finder, Spotlight or Cmd-Tab)
//!   unhides the app, and the window watches for exactly that
//!   ([`App::is_hidden`]) and comes back. Quit from the Dock or the app menu
//!   still quits.
//!   ⚠️ The window is watched from `update()`, which eframe 0.29 keeps calling
//!   for a hidden window on macOS (checked 2026-12-17 with a throwaway spike:
//!   updates kept arriving at the requested rate while hidden, and a
//!   `Visible(true)` sent from another thread brought it back). If an eframe
//!   upgrade stops that, a closed window can no longer be brought back from
//!   the Dock: test it after any upgrade.
//! - **Signing in** starts it through a LaunchAgent in `~/Library/LaunchAgents`
//!   that runs `open -g -a <the .app> --args --background`: through Launch
//!   Services, so it is the same app the Screen Recording permission was given
//!   to, and `-g` keeps it from taking the focus at sign-in.

use std::io;
use std::path::PathBuf;

use objc2_app_kit::NSApplication;
use objc2_foundation::MainThreadMarker;

/// The LaunchAgent's label, and its file name with `.plist`.
const AGENT_LABEL: &str = "com.universalsim.screens.host.background";

/// The running app, from the main thread (where eframe calls `update`).
pub struct App;

impl App {
    /// Hide the whole app, so a click on its Dock icon is what unhides it.
    pub fn hide() {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).hide(None);
        }
    }

    /// Whether the app is hidden. `false` off the main thread.
    #[must_use]
    pub fn is_hidden() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| unsafe { NSApplication::sharedApplication(mtm).isHidden() })
    }
}

fn agent_path() -> Option<PathBuf> {
    Some(dirs_home()?.join("Library/LaunchAgents").join(format!("{AGENT_LABEL}.plist")))
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Whether this is the installed app rather than a `cargo run` build.
#[must_use]
pub fn is_bundled() -> bool {
    app_bundle().is_some()
}

/// The `.app` this binary runs from, if it is one.
fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let text = exe.to_string_lossy();
    let end = text.find(".app/Contents/MacOS/")? + ".app".len();
    Some(PathBuf::from(&text[..end]))
}

/// Start at sign-in, or stop doing so. Idempotent: called at every start and
/// after every change, so a moved app re-points its agent.
///
/// # Errors
/// If the agent cannot be written or removed.
pub fn set_start_at_sign_in(enabled: bool) -> io::Result<()> {
    let Some(path) = agent_path() else { return Ok(()) };
    if !enabled {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    // Only the installed app is started at sign-in (see `is_bundled`).
    let Some(bundle) = app_bundle() else { return Ok(()) };
    let args: Vec<String> = vec![
        "/usr/bin/open".into(),
        "-g".into(),
        "-a".into(),
        bundle.to_string_lossy().into_owned(),
        "--args".into(),
        extender_host_ui::BACKGROUND_ARG.into(),
    ];
    let plist = agent_plist(&args);
    if std::fs::read_to_string(&path).is_ok_and(|old| old == plist) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, plist)
}

fn agent_plist(args: &[String]) -> String {
    let args: String = args
        .iter()
        .map(|a| format!("        <string>{}</string>\n", xml_escape(a)))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n    <key>Label</key>\n    <string>{AGENT_LABEL}</string>\n\
         \x20   <key>ProgramArguments</key>\n    <array>\n{args}    </array>\n\
         \x20   <key>RunAtLoad</key>\n    <true/>\n</dict>\n</plist>\n"
    )
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_opens_the_app_in_the_background() {
        let plist = agent_plist(&[
            "/usr/bin/open".into(),
            "-a".into(),
            "/Applications/Universal Screens & Co.app".into(),
            "--background".into(),
        ]);
        assert!(plist.contains("<string>com.universalsim.screens.host.background</string>"));
        assert!(plist.contains("<string>/Applications/Universal Screens &amp; Co.app</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n    <true/>"));
        assert!(plist.contains("    <key>ProgramArguments</key>\n    <array>\n        <string>/usr/bin/open</string>"));
    }
}
