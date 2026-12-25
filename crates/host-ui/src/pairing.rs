//! The host's paired devices: where they are kept, the question each new one
//! raises, and the window panel that lists them and forgets them.
//!
//! A device that pairs with the code (SPAKE2, see
//! `crates/transport/src/handshake.rs`) is remembered by its key. Whether it may
//! come back **without** the code is the owner's call, asked once in the host
//! window: **Allow easy connect?** (2026-12-17). Until that is answered yes it
//! needs the code every time; once it is, it comes back with no code, even after
//! the host restarts with a new PIN. So the PIN no longer decides who can
//! connect *again*; this list does, and unticking a device, or "Forget", is how
//! a lost phone stops being able to. One copy here, so the three hosts cannot
//! disagree about it.
//!
//! Devices paired before the question existed keep easy connect: they already
//! came back without the code, and an update must not strand them.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui;
use extender_protocol::ClientPlatform;
use extender_transport::{PairedPeer, PairingStore, PeerAuth};

/// The host's pairing file name. A client on the same machine uses
/// `client-pairing.txt` beside it.
pub const HOST_PAIRING_FILE: &str = "host-pairing.txt";

/// `<config dir>/UniversalScreens/host-pairing.txt`.
#[must_use]
pub fn pairing_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("UniversalScreens").join(HOST_PAIRING_FILE))
}

/// The store the accept loop uses. Falls back to one in memory — a fresh
/// identity, nobody remembered — when the file cannot be used, and says why:
/// pairing still works, devices just need the code every time.
#[must_use]
pub fn pairing_store() -> PairingStore {
    let opened = pairing_path()
        .ok_or_else(|| std::io::Error::other("no config folder"))
        .and_then(|p| PairingStore::open(&p));
    match opened {
        Ok(store) => store,
        Err(e) => {
            eprintln!("paired devices unavailable ({e}); every device will need the PIN");
            PairingStore::ephemeral().expect("the OS random number generator is unavailable")
        }
    }
}

/// Put a paired device's name on its line in the list, and if it has just
/// paired with the code and easy connect is not yet allowed for it, ask the
/// owner (see [`show_easy_connect_question`]).
///
/// The handshake that remembers a device runs before its hello, so it can only
/// file it under its address; the hello then says what the device is called.
/// `label` is the name the host already uses for it (the hello's device name,
/// or its platform's label when it sent none). Called for every v2 session, so
/// a renamed phone is relabelled the next time it connects. Best effort: a
/// failure leaves the address, which is what the list showed before.
pub fn name_paired_device(store: &mut PairingStore, auth: PeerAuth, platform: ClientPlatform, label: &str) {
    let Some(key) = auth.key() else { return };
    let label = paired_label(platform, label);
    if let Err(e) = store.rename(&key, &label) {
        eprintln!("could not name the paired device ({e})");
    }
    // Only a pairing made with the code just now raises the question: a device
    // that came back by key already has easy connect.
    if matches!(auth, PeerAuth::Paired { .. }) && store.awaits_easy_connect(&key) {
        ask_easy_connect(key, label);
    } else if matches!(auth, PeerAuth::Known { .. }) {
        easy_connect_used(&label);
    }
}

/// Devices that have just come in by easy connect, with no code, for the
/// window's notice (2026-12-17, James: "Even with easy connect, can we send a
/// notification to say Easy Connect was used on this device, click here to
/// manage authorisations"). Newest last; the notice's ✕ clears it.
static USED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// A host's system notification for the same, where it has one (macOS).
static NOTIFIER: OnceLock<fn(&str)> = OnceLock::new();
/// Set when the owner asks to manage paired devices: from the notice, or by
/// clicking the system notification. The window then shows Paired devices.
static MANAGE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Give the host's system notification for "easy connect was used". It is
/// called on the accept loop's thread with the device's name.
pub fn set_easy_connect_notifier(notify: fn(&str)) {
    let _ = NOTIFIER.set(notify);
}

/// Open the Paired devices window on the next frame (a click on the system
/// notification).
pub fn request_manage_paired() {
    MANAGE.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(ctx) = WINDOW.get() {
        ctx.request_repaint();
    }
}

fn easy_connect_used(label: &str) {
    if let Ok(mut used) = USED.lock() {
        used.retain(|l| l != label);
        used.push(label.to_owned());
    }
    if let Some(notify) = NOTIFIER.get() {
        notify(label);
    }
    if let Some(ctx) = WINDOW.get() {
        ctx.request_repaint();
    }
}

/// What a system notification says when `label` came in by easy connect.
#[must_use]
pub fn easy_connect_used_text(label: &str) -> (String, String) {
    let who = if label.trim().is_empty() { "A device" } else { label };
    (
        "Easy connect was used".to_owned(),
        format!("{who} connected without the code. Click to manage paired devices."),
    )
}

/// The notice that easy connect was used, and the Paired devices window it
/// (or a click on the system notification) opens. `extra` draws below the
/// list (a host's "When the window is closed" switches) and says whether it
/// changed anything. Returns whether anything changed, so the host can start
/// or stop running in the background.
pub fn show_easy_connect_notice(
    ctx: &egui::Context,
    panel: &mut PairedDevicesPanel,
    extra: impl FnOnce(&mut egui::Ui, bool) -> bool,
) -> bool {
    let _ = WINDOW.get_or_init(|| ctx.clone());
    let used: Vec<String> = USED.lock().map(|u| u.clone()).unwrap_or_default();
    if !used.is_empty() {
        let mut close = false;
        egui::Window::new("Easy connect was used")
            .id(egui::Id::new("easy_connect_used"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .show(ctx, |ui| {
                ui.set_max_width(320.0);
                let who = match used.as_slice() {
                    [one] => one.clone(),
                    [.., last] => format!("{last} and {} more", used.len() - 1),
                    [] => String::new(),
                };
                ui.label(format!("{who} connected without the code."));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if crate::look::button(ui, "Manage paired devices", crate::look::Rank::Primary).clicked() {
                        MANAGE.store(true, std::sync::atomic::Ordering::Relaxed);
                        close = true;
                    }
                    if crate::look::button(ui, "Put away", crate::look::Rank::Quiet).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            if let Ok(mut u) = USED.lock() {
                u.clear();
            }
        }
    }

    let mut changed = false;
    if MANAGE.load(std::sync::atomic::Ordering::Relaxed) {
        let mut open = true;
        egui::Window::new("Paired devices")
            .id(egui::Id::new("paired_devices_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                changed |= panel.ui(ui);
                let easy = panel.any_easy_connect();
                changed |= extra(ui, easy);
            });
        if !open {
            MANAGE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        if let Ok(mut u) = USED.lock() {
            u.clear();
        }
    }
    changed
}

/// A device that has just paired with the code, waiting for its owner's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct EasyConnectAsk {
    key: [u8; 32],
    label: String,
}

/// The questions waiting for the window. The accept loop runs on its own
/// thread in all three hosts, so this is how a pairing there reaches the
/// window without threading a new handle through each host's serve loop.
static ASKS: Mutex<Vec<EasyConnectAsk>> = Mutex::new(Vec::new());
/// The window's context, so a new question repaints it at once.
static WINDOW: OnceLock<egui::Context> = OnceLock::new();

fn ask_easy_connect(key: [u8; 32], label: String) {
    if let Ok(mut asks) = ASKS.lock() {
        asks.retain(|a| a.key != key);
        asks.push(EasyConnectAsk { key, label });
    }
    if let Some(ctx) = WINDOW.get() {
        ctx.request_repaint();
    }
}

/// Whether any paired device has easy connect: what keeping the host running
/// with its window closed, and starting it at sign-in, are for.
#[must_use]
pub fn easy_connect_in_use() -> bool {
    pairing_path()
        .and_then(|p| PairingStore::open(&p).ok())
        .is_some_and(|s| s.peers().iter().any(|p| p.easy_connect))
}

/// "Allow easy connect?", asked once for each device that pairs with the code,
/// in the middle of the host window. `where_it_works` finishes the sentence
/// about when it can connect: each host says what is true of it (Windows and
/// macOS keep running with the window closed; Linux does not).
///
/// Unanswered means not allowed: the device keeps needing the code. "Not now"
/// leaves it that way, and it is asked again the next time it pairs.
///
/// Returns `Some(allowed)` on the frame the owner answers.
pub fn show_easy_connect_question(ctx: &egui::Context, where_it_works: &str) -> Option<bool> {
    let _ = WINDOW.get_or_init(|| ctx.clone());
    let ask = ASKS.lock().ok()?.first().cloned()?;
    let mut answer = None;
    egui::Window::new("Allow easy connect?")
        .id(egui::Id::new("easy_connect_question"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_max_width(320.0);
            let who = if ask.label.trim().is_empty() { "This device" } else { ask.label.as_str() };
            ui.label(egui::RichText::new(format!("{who} connected with the code.")).strong());
            ui.add_space(4.0);
            ui.label(format!(
                "With easy connect it connects to this computer without the code from now on, \
                 {where_it_works}. Handy for your own phone in another room."
            ));
            ui.add_space(4.0);
            ui.small("Only allow devices that are yours. You can turn it off for any device under Paired devices.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if crate::look::button(ui, "Allow easy connect", crate::look::Rank::Primary).clicked() {
                    answer = Some(true);
                }
                if crate::look::button(ui, "Not now", crate::look::Rank::Default).clicked() {
                    answer = Some(false);
                }
            });
        });
    let allowed = answer?;
    if allowed {
        let saved = pairing_path()
            .ok_or_else(|| std::io::Error::other("no config folder"))
            .and_then(|p| PairingStore::open(&p))
            .and_then(|mut s| s.set_easy_connect(&ask.key, true));
        if let Err(e) = saved {
            eprintln!("could not allow easy connect ({e})");
        }
    }
    if let Ok(mut asks) = ASKS.lock() {
        asks.retain(|a| a.key != ask.key);
    }
    Some(allowed)
}

/// The name for the paired list. Only the browser client reports no platform,
/// and it sends no device name either, so the generic "Universal Screens" a
/// virtual display would get reads better here as what it is.
fn paired_label(platform: ClientPlatform, label: &str) -> String {
    if platform == ClientPlatform::Unknown && label == platform.device_label() {
        "Web browser".to_owned()
    } else {
        label.to_owned()
    }
}

/// "Paired devices": who can reconnect without the PIN (easy connect, per
/// device), and the button that forgets them all.
#[derive(Default)]
pub struct PairedDevicesPanel {
    /// The list as last read, and when, so an open menu does not re-read the
    /// file on every frame.
    cached: Option<(Instant, Vec<PairedPeer>)>,
    /// What the last "Forget" did, shown under the button.
    outcome: Option<String>,
    /// "Forget" was pressed and the host has not acted on it yet.
    forgot: bool,
}

/// How long a read of the list is reused while the menu stays open.
const REFRESH: Duration = Duration::from_secs(1);

impl PairedDevicesPanel {
    fn peers(&mut self) -> &[PairedPeer] {
        let stale = self.cached.as_ref().is_none_or(|(at, _)| at.elapsed() > REFRESH);
        if stale {
            let peers = pairing_path()
                .and_then(|p| PairingStore::open(&p).ok())
                .map(|s| s.peers().to_vec())
                .unwrap_or_default();
            self.cached = Some((Instant::now(), peers));
        }
        self.cached.as_ref().map_or(&[], |(_, p)| p.as_slice())
    }

    /// Whether any listed device has easy connect (from the cached read).
    pub fn any_easy_connect(&mut self) -> bool {
        self.peers().iter().any(|p| p.easy_connect)
    }

    /// Whether "Forget" was pressed since the last call. The host then ends the
    /// connections it has, so forgetting covers a device that is connected now.
    pub fn take_forgot(&mut self) -> bool {
        std::mem::take(&mut self.forgot)
    }

    /// Draw the panel (inside a menu). Returns whether an easy connect switch
    /// was changed, so the host can start or stop running in the background.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.set_max_width(320.0);
        let mut changed = false;
        let peers = self.peers().to_vec();
        ui.label(egui::RichText::new(paired_count(peers.len())).strong());
        ui.small(
            "A device connects the first time with the code. Ticked devices have easy connect: \
             they connect without the code from then on, even after it changes.",
        );
        if !peers.is_empty() {
            ui.add_space(4.0);
            for peer in peers.iter().rev().take(8) {
                let label = if peer.label.trim().is_empty() { "A device" } else { peer.label.as_str() };
                let mut easy = peer.easy_connect;
                ui.add_space(2.0);
                if crate::look::tick(ui, &mut easy, label).changed() {
                    changed |= set_easy_connect(&peer.key, easy);
                }
                ui.horizontal(|ui| {
                    ui.add_space(36.0);
                    ui.small(format!(
                        "paired {} (key {})",
                        civil_date(peer.paired_at),
                        extender_transport::pairing::short(&peer.key)
                    ));
                });
            }
            if peers.len() > 8 {
                ui.small(format!("…and {} more", peers.len() - 8));
            }
            ui.add_space(4.0);
            if crate::look::button(ui, "Forget all paired devices", crate::look::Rank::Danger).clicked() {
                self.outcome = Some(forget_all());
                self.forgot = true;
                changed = true;
            }
            ui.small(
                "Every device will need the PIN again. Do this if a phone or computer \
                 that paired is lost, or no longer yours.",
            );
        }
        if let Some(outcome) = &self.outcome {
            ui.small(outcome.as_str());
        }
        if changed {
            self.cached = None;
        }
        changed
    }
}

fn set_easy_connect(key: &[u8; 32], allowed: bool) -> bool {
    let result = pairing_path()
        .ok_or_else(|| std::io::Error::other("no config folder"))
        .and_then(|p| PairingStore::open(&p))
        .and_then(|mut s| s.set_easy_connect(key, allowed));
    match result {
        Ok(found) => found,
        Err(e) => {
            eprintln!("could not change easy connect ({e})");
            false
        }
    }
}

/// "No devices paired" / "1 device paired" / "3 devices paired".
#[must_use]
pub fn paired_count(n: usize) -> String {
    match n {
        0 => "No devices paired yet".to_owned(),
        1 => "1 device paired".to_owned(),
        n => format!("{n} devices paired"),
    }
}

fn forget_all() -> String {
    let result = pairing_path()
        .ok_or_else(|| std::io::Error::other("no config folder"))
        .and_then(|p| PairingStore::open(&p))
        .and_then(|mut s| s.forget_all());
    match result {
        Ok(()) => "Forgotten. Each device needs the PIN on its next connection.".to_owned(),
        Err(e) => format!("Could not forget them: {e}"),
    }
}

/// `YYYY-MM-DD` (UTC) for unix seconds — Howard Hinnant's days-to-civil, so
/// the hosts need no date library for one label.
#[must_use]
pub fn civil_date(unix: u64) -> String {
    let days = i64::try_from(unix / 86_400).unwrap_or(0);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pairing_raises_the_question_and_a_returning_device_does_not() {
        let mut store = PairingStore::ephemeral().unwrap();
        store.remember_pairing([5u8; 32], "10.0.0.9").unwrap();
        name_paired_device(&mut store, PeerAuth::Paired { key: [5u8; 32] }, ClientPlatform::Android, "Pixel 8");
        let asked = |key: [u8; 32]| ASKS.lock().unwrap().iter().any(|a| a.key == key);
        assert!(asked([5u8; 32]), "paired with the code, not yet allowed: asked");

        // Allowed already (paired before the question existed): not asked.
        store.remember([6u8; 32], "10.0.0.10").unwrap();
        name_paired_device(&mut store, PeerAuth::Paired { key: [6u8; 32] }, ClientPlatform::Ios, "iPhone");
        assert!(!asked([6u8; 32]));
        // A device back by key is never asked.
        store.remember_pairing([4u8; 32], "10.0.0.11").unwrap();
        name_paired_device(&mut store, PeerAuth::Known { key: [4u8; 32] }, ClientPlatform::Ios, "iPad");
        assert!(!asked([4u8; 32]));
        ASKS.lock().unwrap().retain(|a| a.key != [5u8; 32]);
        // ...but its coming back is recorded for the "Easy connect was used" notice.
        assert!(USED.lock().unwrap().iter().any(|l| l.contains("iPad")));
    }

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(951_782_400), "2000-02-29");
        assert_eq!(civil_date(1_791_072_000), "2026-10-04");
    }

    #[test]
    fn a_browser_is_named_as_one() {
        assert_eq!(paired_label(ClientPlatform::Unknown, "Universal Screens"), "Web browser");
        assert_eq!(paired_label(ClientPlatform::Android, "Pixel 8"), "Pixel 8");
        assert_eq!(paired_label(ClientPlatform::Ios, "iOS device"), "iOS device");
    }

    #[test]
    fn naming_needs_a_v2_key() {
        let mut store = PairingStore::ephemeral().unwrap();
        store.remember([3u8; 32], "10.0.0.7").unwrap();
        name_paired_device(&mut store, PeerAuth::LegacyPin, ClientPlatform::Android, "Pixel 8");
        assert_eq!(store.peers()[0].label, "10.0.0.7", "a v1 peer has no key to name");
        name_paired_device(&mut store, PeerAuth::Known { key: [3u8; 32] }, ClientPlatform::Android, "Pixel 8");
        assert_eq!(store.peers()[0].label, "Pixel 8");
    }

    #[test]
    fn counts_read_as_english() {
        assert_eq!(paired_count(0), "No devices paired yet");
        assert_eq!(paired_count(1), "1 device paired");
        assert_eq!(paired_count(4), "4 devices paired");
    }
}
