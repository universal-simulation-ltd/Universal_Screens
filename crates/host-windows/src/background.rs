//! The Windows half of keeping the host running with its window closed, for
//! devices with easy connect (host-ui's `background` has the why).
//!
//! - **Closing the window** minimises it to the taskbar instead, still serving.
//!   Clicking its taskbar button brings it back; right-click ▸ Close window on
//!   the taskbar button closes it the same way, so quitting is the switch
//!   "Quit when this window is closed" under Paired devices, or Task Manager.
//!   (A system-tray icon would need a new dependency and a Windows machine to
//!   test it on; the taskbar needs neither. 2026-12-17.)
//! - **Signing in** starts it through the per-user `Run` key, with
//!   `--background`: it starts serving, minimised.

use std::io;

use windows::core::w;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

/// The per-user programs started at sign-in.
const RUN_KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// This app's value under it.
const RUN_VALUE: windows::core::PCWSTR = w!("Universal Screens");

/// Whether this is the installed app rather than a `cargo run` build, whose
/// binary under `target\` must not be started at every sign-in.
#[must_use]
pub fn is_installed() -> bool {
    std::env::current_exe().is_ok_and(|exe| !exe.components().any(|c| c.as_os_str() == "target"))
}

/// The `Run` value: this binary, quoted, then the background argument.
fn run_command(exe: &str) -> String {
    format!("\"{exe}\" {}", extender_host_ui::BACKGROUND_ARG)
}

/// Start at sign-in, or stop doing so. Idempotent: called at every start and
/// after every change, so a moved app re-points its value.
///
/// # Errors
/// If the value cannot be written or removed.
pub fn set_start_at_sign_in(enabled: bool) -> io::Result<()> {
    if !enabled {
        let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE) };
        return if err == ERROR_SUCCESS || err == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(err.0 as i32))
        };
    }
    let exe = std::env::current_exe()?;
    let command = run_command(&exe.to_string_lossy());
    // REG_SZ data is the UTF-16 string with its terminating NUL.
    let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
    let err = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            RUN_VALUE,
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        )
    };
    if err == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(err.0 as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_value_quotes_the_path() {
        assert_eq!(
            run_command(r"C:\Program Files\Universal Screens\host.exe"),
            r#""C:\Program Files\Universal Screens\host.exe" --background"#
        );
    }
}
