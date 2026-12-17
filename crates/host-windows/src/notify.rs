//! "Easy connect was used" as a Windows notification (a toast), the Windows
//! half of the macOS one in host-macos's `notify` (2026-12-17, James: "Even
//! with easy connect, can we send a notification to say Easy Connect was used
//! on this device, click here to manage authorisations").
//!
//! Each time a device comes in by easy connect (by key, with no code), the host
//! shows a toast. Clicking it brings the window back from the taskbar and opens
//! Paired devices, where its tick can be taken off.
//!
//! - **Who it comes from.** An unpackaged app needs an AppUserModelID that
//!   Windows can name. Ours is registered under
//!   `HKCU\Software\Classes\AppUserModelId\UNISIM.UniversalScreens` with the
//!   app's name and icon (the installer writes the same key and deletes it on
//!   uninstall). The process keeps its default ID, so the taskbar button and
//!   pinned shortcuts group exactly as before.
//! - **The click** is handled in-process (the toast's `Activated` event), which
//!   works while the host is running, which is whenever it can post one. A
//!   toast clicked later from the notification centre, after the host has
//!   quit, does nothing: that would need a COM activator, which is more than
//!   this is worth.
//! - Windows' own settings (Settings ▸ System ▸ Notifications ▸ Universal
//!   Screens, or Do not disturb) can silence it; the window's notice still
//!   shows.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use windows::core::{HSTRING, PCWSTR};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};

/// The AppUserModelID toasts are posted under. The installer registers the
/// same one (installer/universal-screens.iss ▸ [Registry]).
pub const AUMID: &str = "UNISIM.UniversalScreens";

/// The host window, for a click to bring it back. Set by the GUI each frame.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Toasts still on screen or in the notification centre: a toast's
/// `Activated` handler only runs while its object is alive. The last few are
/// kept; older ones go quietly.
static LIVE: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());
const KEEP: usize = 8;

/// Remember the host window so a click on a toast can restore it.
pub fn set_window(hwnd: HWND) {
    WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
}

/// Set up toasts: register the app's name and icon for them, and give
/// host-ui the hook its accept loop calls. Call once at start.
pub fn init() {
    // WinRT needs COM on the posting thread (the accept loop's): keep the
    // process's multithreaded apartment alive for every thread.
    if let Err(e) = unsafe { CoIncrementMTAUsage() } {
        eprintln!("notifications off: COM did not start ({e})");
        return;
    }
    if let Err(e) = register() {
        eprintln!("notifications may show without the app's name ({e})");
    }
    extender_host_ui::set_easy_connect_notifier(post);
}

/// `HKCU\Software\Classes\AppUserModelId\<AUMID>`: DisplayName and IconUri.
/// Idempotent, so a moved app re-points its icon.
fn register() -> std::io::Result<()> {
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{AUMID}"));
    set_string(&key, "DisplayName", "Universal Screens")?;
    // The installer puts app-icon.ico beside the exe; a dev build uses the one
    // in the repo.
    let exe = std::env::current_exe()?;
    let dir = exe.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let icon = [
        dir.join("app-icon.ico"),
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("app-icon.ico"),
    ]
    .into_iter()
    .find(|p| p.is_file());
    if let Some(icon) = icon {
        set_string(&key, "IconUri", &icon.to_string_lossy())?;
    }
    Ok(())
}

fn set_string(key: &HSTRING, name: &str, value: &str) -> std::io::Result<()> {
    let name = HSTRING::from(name);
    let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let err = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        )
    };
    if err == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(err.0 as i32))
    }
}

/// Post "Easy connect was used" for `label`. Called on the accept loop's
/// thread; failures are logged, never fatal.
fn post(label: &str) {
    if let Err(e) = try_post(label) {
        eprintln!("could not show the easy connect notification ({e})");
    }
}

fn try_post(label: &str) -> windows::core::Result<()> {
    let (title, body) = extender_host_ui::easy_connect_used_text(label);
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(toast_xml(&title, &body)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    toast.Activated(&TypedEventHandler::new(|_, _| {
        on_click();
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))?.Show(&toast)?;
    if let Ok(mut live) = LIVE.lock() {
        live.push(toast);
        let extra = live.len().saturating_sub(KEEP);
        live.drain(..extra);
    }
    Ok(())
}

/// A click on the toast: open Paired devices and bring the window back.
fn on_click() {
    extender_host_ui::request_manage_paired();
    let raw = WINDOW.load(Ordering::Relaxed);
    if raw != 0 {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// The toast's XML: a title and a line, and `launch` so a click activates it.
fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast launch=\"manage-paired\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )
}

/// XML text escaping: a device's name is whatever its owner typed.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_name_cannot_break_the_toast() {
        let xml = toast_xml("Easy connect was used", "Bob's <phone> & \"tab\" connected");
        assert!(xml.contains("Bob&apos;s &lt;phone&gt; &amp; &quot;tab&quot; connected"));
        let doc = XmlDocument::new().unwrap();
        doc.LoadXml(&HSTRING::from(xml)).unwrap();
    }

    /// Posts a real toast and finds it in the notification centre. Shows on
    /// the desktop, so it is opt-in: `cargo test -p extender-host-windows --
    /// --ignored a_real_toast`.
    #[test]
    #[ignore = "shows a real notification on this PC"]
    fn a_real_toast_reaches_the_notification_centre() {
        unsafe { CoIncrementMTAUsage() }.unwrap();
        register().unwrap();
        let setting = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
            .unwrap()
            .Setting()
            .unwrap();
        assert_eq!(setting, windows::UI::Notifications::NotificationSetting::Enabled, "notifications are off for this app");
        try_post("Test device").unwrap();
        let history = ToastNotificationManager::History().unwrap();
        let shown = history.GetHistoryWithId(&HSTRING::from(AUMID)).unwrap();
        assert!(shown.Size().unwrap() >= 1, "Windows did not keep the toast");
    }
}
