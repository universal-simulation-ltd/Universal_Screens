//! One copy at a time (`Docs_UNI_SIM/desktop-apps.md` rule 1.13, James
//! 2026-12-22: "Yes, one copy").
//!
//! A second copy of the host window would bind the next free port and
//! advertise itself as a second computer on the phone. So the window holds a
//! named mutex for its whole life; a second launch finds it held, brings the
//! running window forward (shown, restored, in front) and exits.
//!
//! Only the GUI takes the lock. The command-line modes (headless serving, the
//! probes) are for development and may run beside it.

use std::path::PathBuf;

use windows::core::{w, BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, SetForegroundWindow, ShowWindow,
    SW_RESTORE, SW_SHOW,
};

/// The window's title, as `gui::run` sets it.
const TITLE: &str = "Universal Screens";

/// Take the lock. `true`: this is the only copy, carry on (the lock is held
/// until the process exits). `false`: another copy already runs; its window
/// has been brought forward unless `quietly` (a start at sign-in, which should
/// not pop a window up over the desktop).
pub fn claim(quietly: bool) -> bool {
    // Local\ = this sign-in session: another person signed in on the same PC
    // runs their own host.
    let handle = unsafe { CreateMutexW(None, false, w!("Local\\UniversalScreensHost")) };
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    match handle {
        // Deliberately never closed: Windows releases it when the process ends.
        Ok(_) if !already => true,
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            if !quietly {
                bring_forward();
            }
            false
        }
        // No mutex at all (should not happen): better two copies than none.
        Err(_) => true,
    }
}

/// Show, restore and raise the other copy's window: the one titled
/// "Universal Screens" belonging to a process running this same program
/// (a title alone could match an Explorer window open on the install folder).
fn bring_forward() {
    let Ok(me) = std::env::current_exe() else { return };
    let mut found = Found { me, hwnd: None };
    unsafe {
        let _ = EnumWindows(Some(each_window), LPARAM(&mut found as *mut Found as isize));
        if let Some(hwnd) = found.hwnd {
            // SW_SHOW first for a copy started hidden at sign-in, then restore
            // it if it was minimised to the taskbar, as a toast click does.
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

struct Found {
    me: PathBuf,
    hwnd: Option<HWND>,
}

unsafe extern "system" fn each_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let found = &mut *(lparam.0 as *mut Found);
    let mut title = [0u16; 64];
    let n = GetWindowTextW(hwnd, &mut title);
    if n <= 0 || String::from_utf16_lossy(&title[..n as usize]) != TITLE {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == std::process::id() {
        return BOOL(1);
    }
    if exe_of(pid).is_some_and(|p| same_file(&p, &found.me)) {
        found.hwnd = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn exe_of(pid: u32) -> Option<PathBuf> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        ok.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// Paths compared case-insensitively, as Windows does.
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_compare_without_case() {
        assert!(same_file(
            std::path::Path::new(r"C:\Users\A\AppData\Local\Programs\Universal Screens\extender-host-windows.exe"),
            std::path::Path::new(r"c:\users\a\appdata\local\programs\universal screens\EXTENDER-HOST-WINDOWS.EXE"),
        ));
        assert!(!same_file(std::path::Path::new(r"C:\a.exe"), std::path::Path::new(r"C:\b.exe")));
    }
}
