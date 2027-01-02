//! Chrome and helpers shared by the desktop hosts' control windows.
//!
//! `host-windows/src/gui.rs` and `host-macos/src/gui.rs` grew as independent
//! copies of the same window — 1,598 and 1,451 lines, and drifting apart in
//! ways nobody chose. This crate holds the parts that were still character-for-
//! character identical, plus three that differed only in comments and rustfmt,
//! so there is one copy to fix instead of two.
//!
//! ⚠️ **What is deliberately NOT here.** `HostApp`, its `impl`, and its
//! `eframe::App` are the genuinely platform-divergent core (0.70 and 0.50
//! similarity) and stay in each host. So does `RecentConn`: macOS carries an
//! extra `name: Option<String>` that Windows does not, which is a real feature
//! difference, and unifying it is a behaviour decision rather than an
//! extraction. `best_lan_ip` differs completely (0.12) and is platform work.
//!
//! ⚠️ **`APP_VERSION` must never move into this crate.** It is
//! `env!("CARGO_PKG_VERSION")`, which resolves against the crate being
//! compiled — hoisting it here would silently make every host's About box
//! report *host-ui's* version instead of its own. It stays defined in each host.
//!
//! ⚠️ The Linux host is **not** a consumer of the *chrome*. `host-linux/src/gui.rs`
//! shares only ~28 lines with these two: it shipped a deliberately lean window
//! rather than a third copy of this one. Wiring that in would mean growing it to
//! match, which is the opposite of the point.
//!
//! It does take [`about_panel`] (2026-08-29), the PIN — [`gen_pin`],
//! [`startup_pin`] and [`OwnPinEditor`] (2026-09-11). The distinction is worth
//! holding onto — layout may differ per platform, but a *claim about the
//! product* (where your screen goes, the licence, the version) must not, and
//! three hand-written About boxes is exactly how it would end up doing so. The
//! PIN is the same kind of thing: it is the encryption key, so how it is made
//! and when it changes must not differ by platform. Linux carried its own
//! clock-seeded copy of `gen_pin` until then.

pub mod account;
pub use account::{account_menu_row, show_account_window, UserAccount};
mod secret_store;

pub mod background;
pub use background::{started_in_background, BackgroundPrefs, BACKGROUND_ARG, BACKGROUND_KEY};

pub mod log;

pub mod knowledge;
// The shared look: the phone's page and the suite's controls (2026-12-19).
pub mod look;
pub use knowledge::{show_knowledge_window, KnowledgeReader, KB_LANGUAGE_KEY};

pub mod pairing;
pub use pairing::{
    easy_connect_in_use, easy_connect_used_text, name_paired_device, pairing_store, request_manage_paired,
    set_easy_connect_notifier, show_easy_connect_notice, show_easy_connect_question, PairedDevicesPanel,
};

pub mod remote;
pub use remote::{RemoteAccessPanel, REMOTE_CLIENT_URL};

pub mod sessions;
pub use sessions::{SessionGuard, Sessions};

pub mod update;
pub use update::{short_version, UpdateNotice};

pub mod viewer;
pub use viewer::{ViewerPanel, ViewerPrefs};

use std::net::TcpListener;

use eframe::egui;
use extender_protocol::ClientPlatform;

/// Borrowed Wi-Fi credentials for [`connect_url`].
///
/// Each host has its own `wifi::WifiInfo` — same three fields, but different
/// inherent methods (macOS has `masked_password`, Windows has `qr_payload`) and
/// a different way of obtaining them. Rather than hoist that platform work into
/// this crate, `connect_url` takes the three values it actually reads and each
/// host converts at the call site.
#[derive(Clone, Copy, Debug)]
pub struct WifiQr<'a> {
    pub ssid: &'a str,
    /// `None` for an open network — the QR then carries no `pass=`.
    pub password: Option<&'a str>,
    /// QR auth tag: `"WPA"`, `"WEP"`, or `"nopass"`.
    pub auth: &'a str,
}

pub const BASE_PORT: u16 = 9000;

pub const BRAND: egui::Color32 = egui::Color32::from_rgb(0xe0, 0x55, 0x04);

pub const RECENT_MAX: usize = 8;

pub const CHANGELOG_URL: &str = "https://changelog.unisim.co.uk";

/// Recent user-visible changes, newest first — the `screens` entries from the
/// suite changelog at changelog.unisim.co.uk, trimmed to a line each.
///
/// ⚠️ A SNAPSHOT, and deliberately so: the host is a desktop binary with no
/// network fetch on the changelog path, so this cannot track the live feed the
/// way the SDK's ChangelogMenu does in the web apps. "See all" links out to the
/// real thing. It previously listed *features* ("Universal navbar with Actions &
/// Profile menus"), which is not what a "what's new" menu is for.
pub const CHANGELOG: &[&str] = &[
    "• Mac: Cmd, Shift, Option and Ctrl shortcuts from a phone in Remote control",
    "• Mac: no longer closes by itself during Remote control when its own window is in front",
    "• Mac: reconnect after a phone drops, without restarting the app",
    "• A small log on this computer says why a connection ended",
    "• Tells you when a newer version is out, with a one-click download",
    "• Remote control: tap where you want to click; the phone keyboard opens on a text box",
    "• Easy connect: your own devices reconnect without the PIN",
    "• The top bar matches the website: one Actions menu, and Tune this app for settings",
    "• Opening it twice brings the window forward instead of starting a second copy",
    "• Remote access offers a fresh code after each session, and sessions last past 10 minutes",
    "• Remote access on Linux too",
    "• Pairing with SPAKE2: a recorded session can't be used to crack the PIN",
    "• Wrong PINs slow down: repeated guesses make the host wait, up to 5 minutes",
    "• Choose your own PIN, so saved devices reconnect after a restart",
    "• Encrypted connections over the LAN (Noise protocol)",
];

pub fn pe(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A 4-digit pairing PIN (1000–9999) from the operating system's random source.
///
/// ⚠️ **Not the clock.** This used to be `1000 + subsec_nanos() % 9000`, which
/// looks random and is not: macOS's clock ticks in microseconds, so
/// `subsec_nanos()` is always a multiple of 1,000 and the PIN could only ever be
/// 1000, 2000 … 9000 — nine values, measured over 100,000 draws on 2026-09-11.
/// Windows' clock ticks in 100 ns, which leaves ninety. The PIN is the Noise
/// pre-shared key (`crates/transport`), so that was the whole of the secret.
pub fn gen_pin() -> u32 {
    let mut bytes = [0u8; 4];
    // No fallback on purpose: anything predictable here reintroduces the bug above.
    getrandom::getrandom(&mut bytes).expect("the OS random number generator is unavailable");
    1000 + u32::from_le_bytes(bytes) % 9000
}

/// The eframe storage key for "Use my own PIN". One key for all three hosts.
pub const OWN_PIN_KEY: &str = "own_pin";
/// Storage key for the "Show another computer here" panel's choices
/// ([`ViewerPrefs`]: size, scaling, side, keep-awake, last address).
pub const VIEWER_KEY: &str = "viewer";

/// Parse the PIN typed into "Use my own PIN": exactly four digits.
///
/// ⚠️ `0000` is refused. On the wire `pin == 0` means "no pairing" — each host's
/// check is `expected_pin != 0 && …` — so saving it would quietly switch the PIN
/// check off while the window said a PIN was set.
pub fn parse_own_pin(text: &str) -> Result<u32, &'static str> {
    let text = text.trim();
    if text.len() != 4 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Enter exactly four digits.");
    }
    match text.parse::<u32>() {
        Ok(0) => Err("0000 would switch the PIN off; choose another."),
        Ok(pin) => Ok(pin),
        Err(_) => Err("Enter exactly four digits."),
    }
}

/// The PIN a host starts with: your own when you've set one, otherwise a fresh
/// random one. A stored value no client could type (0, or over four digits) is
/// ignored rather than trusted.
pub fn startup_pin(own: Option<u32>) -> u32 {
    own.filter(|pin| (1..=9999).contains(pin)).unwrap_or_else(gen_pin)
}

/// What the user did in [`OwnPinEditor`]. The host applies it: it owns the
/// running PIN, and has to restart its listener for a new one to be enforced.
pub enum OwnPinChange {
    /// Keep this PIN across restarts.
    Set(u32),
    /// Back to the default: a fresh PIN every start, starting now.
    Cleared,
}

/// "Use my own PIN" — the opt-in that keeps one PIN across restarts.
///
/// **Off by default, deliberately.** With it off the host picks a new PIN each
/// time it starts, so a PIN that was seen or shared stops working at the next
/// start. With it on, anyone who ever learned the PIN can pair until it is
/// changed. The panel says so, because that trade is the user's to make.
///
/// Since pairing is remembered (v0.4), a device that paired once reconnects
/// with its key whatever the PIN is — so this matters only for pairing *new*
/// devices, and for v0.3 apps, which still need the current PIN every time.
///
/// The PIN itself is never drawn here: the main window's reveal-on-click is the
/// one place it is shown, and this menu may be on a screen being mirrored.
#[derive(Default)]
pub struct OwnPinEditor {
    draft: String,
    error: Option<&'static str>,
}

impl OwnPinEditor {
    /// Draw the editor. `own` is the saved PIN (`None` = off).
    pub fn ui(&mut self, ui: &mut egui::Ui, own: Option<u32>) -> Option<OwnPinChange> {
        let mut change = None;
        ui.set_max_width(300.0);
        ui.label(
            egui::RichText::new(if own.is_some() {
                "On: this host keeps the PIN you chose"
            } else {
                "Off: a new PIN every time the host starts"
            })
            .strong(),
        );
        ui.small(
            "Paired devices reconnect without any PIN. Keep one PIN only if you want \
             to pair new devices, or older apps that can't pair, without reading a \
             fresh one off this screen.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.draft)
                    .hint_text("4 digits")
                    .char_limit(4)
                    .desired_width(64.0),
            );
            self.draft.retain(|c| c.is_ascii_digit());
            let label = if own.is_some() { "Change" } else { "Use this PIN" };
            let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if crate::look::button(ui, label, crate::look::Rank::Primary).clicked() || entered {
                match parse_own_pin(&self.draft) {
                    Ok(pin) => {
                        change = Some(OwnPinChange::Set(pin));
                        self.draft.clear();
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        });
        if let Some(e) = self.error {
            let red = ui.visuals().error_fg_color;
            ui.colored_label(red, e);
        }
        if own.is_some() && crate::look::button(ui, "Turn off, and change the PIN now", crate::look::Rank::Default).clicked() {
            change = Some(OwnPinChange::Cleared);
            self.error = None;
        }
        ui.add_space(4.0);
        // ⚠️ Keep in step with `extender_transport::guard` (3 free, then 1 s
        // doubling to 5 min). Until 2026-09-13 this said wrong guesses weren't
        // rate-limited, which was true then.
        ui.small(
            "Anyone who learns it can pair until you change it, and a device that \
             pairs stays paired until you forget it (Paired devices). After three wrong \
             PINs in a row the host pauses before the next try (longer each time, up \
             to 5 minutes), but four digits can still be guessed in the end, so not \
             1234, and not a year.",
        );
        change
    }
}

/// A short room code for cross-network remote access. Six chars from an
/// ambiguity-free alphabet (no 0/O, 1/I) so it's easy to read out over a call.
/// Seeded from the clock — collisions are harmless (the rendezvous just pairs
/// whoever shares a code), so no RNG dependency is pulled in.
pub fn gen_room_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // 32 chars, no 0/O/1/I
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0u64, |d| d.as_nanos() as u64)
        ^ (std::process::id() as u64).rotate_left(17);
    let mut code = String::with_capacity(6);
    for _ in 0..6 {
        // xorshift step — plenty for a non-secret, human-readable pairing code.
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        code.push(ALPHABET[(seed % 32) as usize] as char);
    }
    code
}

/// Truncate a label to `max` chars with an ellipsis, so a long machine name
/// doesn't overrun an orbit node.
pub fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn platform_tag(p: ClientPlatform) -> &'static str {
    match p {
        ClientPlatform::Windows => "windows",
        ClientPlatform::Macos => "macos",
        ClientPlatform::Linux => "linux",
        ClientPlatform::Android => "android",
        ClientPlatform::Ios => "ios",
        ClientPlatform::Unknown => "unknown",
    }
}

pub fn platform_display(tag: &str) -> &str {
    match tag {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        "android" => "Android",
        "ios" => "iOS",
        _ => "Unknown device",
    }
}

pub fn sep_dot(ui: &mut egui::Ui, dark: bool) {
    let c = if dark {
        egui::Color32::from_rgb(0x47, 0x55, 0x69)
    } else {
        egui::Color32::from_rgb(0xcb, 0xd5, 0xe1)
    };
    ui.label(egui::RichText::new("·").color(c).size(16.0));
}

pub fn style_navbar(ui: &mut egui::Ui, dark: bool) {
    let link = if dark {
        egui::Color32::from_rgb(0xcb, 0xd5, 0xe1)
    } else {
        egui::Color32::from_rgb(0x37, 0x41, 0x51)
    };
    let hover = if dark {
        egui::Color32::from_rgb(0xf8, 0xfa, 0xfc)
    } else {
        egui::Color32::from_rgb(0x0f, 0x17, 0x2a)
    };
    let tint = egui::Color32::from_rgba_unmultiplied(
        BRAND.r(),
        BRAND.g(),
        BRAND.b(),
        if dark { 46 } else { 26 },
    );
    let round = egui::Rounding::same(8.0);

    let s = ui.style_mut();
    s.spacing.button_padding = egui::vec2(10.0, 6.0);
    s.spacing.item_spacing.x = 6.0;
    s.visuals.menu_rounding = egui::Rounding::same(10.0);
    if let Some(font) = s.text_styles.get_mut(&egui::TextStyle::Button) {
        font.size = 14.0;
    }

    let w = &mut s.visuals.widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.bg_stroke = egui::Stroke::NONE;
        v.rounding = round;
        v.expansion = 0.0;
    }
    w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    w.inactive.bg_fill = egui::Color32::TRANSPARENT;
    w.inactive.fg_stroke.color = link;
    for v in [&mut w.hovered, &mut w.active, &mut w.open] {
        v.weak_bg_fill = tint;
        v.bg_fill = tint;
        v.fg_stroke.color = hover;
    }
}

/// The repository behind every surface of this app.
pub const REPO_URL: &str = "https://github.com/universal-simulation-ltd/Universal_Screens";
/// Where "Report a problem" goes.
pub const ISSUES_URL: &str = "https://github.com/universal-simulation-ltd/Universal_Screens/issues";
/// Where "Contact us" goes.
pub const SUPPORT_URL: &str = "https://unisim.co.uk/#contact";

/// "About this app" — the same answer the web apps give, given here.
///
/// Every other app in the suite got this on 2026-08-29 as the SDK's
/// `<AboutAppDialog>`, reached through an Advanced section of the Actions menu.
/// Universal Screens cannot use that component — the SDK is React and this is
/// egui — so the *content* is ported rather than the code: what the app does,
/// what happens to your screen, that it is open source and where the code is,
/// which build you are running, and who to contact.
///
/// ⚠️ **`version` is a parameter and must stay one.** See the crate note: the
/// hosts' `APP_VERSION` is `env!("CARGO_PKG_VERSION")`, which resolves against
/// the crate being compiled. Reading it in here would make every host report
/// *host-ui's* version instead of its own.
///
/// ⚠️ **The privacy paragraph is deliberately not the suite's local-first
/// line.** "Your screen never leaves this computer" would be a lie about an app
/// whose entire purpose is putting your screen on another device. What is true,
/// and what this says, is that it goes to the device you paired with and to
/// nobody else — see `crates/transport/src/lib.rs` for the Noise tunnel that
/// makes the PIN encryption rather than a gate.
pub fn about_panel(ui: &mut egui::Ui, version: &str) {
    ui.set_max_width(340.0);
    ui.label(egui::RichText::new("Universal Screens").strong().size(15.0));
    ui.small("Use a phone or another computer as a second screen, remote control or clicker");
    ui.add_space(8.0);

    about_heading(ui, "Your screen");
    ui.label(
        "It goes to the device you paired with, and to nobody else. The connection \
         is encrypted end to end with your PIN as the key, so neither your network \
         nor the relay behind a remote code can read what is on it.",
    );
    ui.small("Full detail, including what is NOT locked down, is under Security in Tune this app.");
    // ⚠️ Say what DOES leave. The host sends no usage data (no user count since
    // 2026-10-12); only an optional sign-in. It syncs no list — see account.rs.
    // Keep in step with PRIVACY.md.
    ui.small(
        "Your screen is never uploaded to UNI·SIM, and this host sends us no usage data. \
         When it opens it asks downloads.unisim.co.uk whether a newer version is out; \
         nothing about you goes with the question. A small log of connections stays on \
         this computer. Signing in is optional and only \
         tells us who you are.",
    );
    ui.add_space(8.0);

    about_heading(ui, "Open source");
    ui.label("Free and open source under the GNU AGPL v3 or later, every line of it public.");
    ui.horizontal(|ui| {
        ui.hyperlink_to("View the source ↗", REPO_URL);
        ui.hyperlink_to("Report a problem ↗", ISSUES_URL);
    });
    ui.add_space(8.0);

    about_heading(ui, "Version");
    ui.label(egui::RichText::new(format!("v{}", short_version(version))).strong());
    ui.hyperlink_to("What's new ↗", CHANGELOG_URL);
    ui.add_space(8.0);

    about_heading(ui, "Support");
    ui.label("Questions, or something not working as it should?");
    ui.hyperlink_to("Contact us ↗", SUPPORT_URL);
    ui.add_space(12.0);

    // The suite's sign-off (James, 2026-12-18), as in the SDK About dialog.
    ui.label("All free of charge. All free of ads.\nLove, UNI·SIM");
}

/// The small uppercase section label the About panel is built from — the same
/// rhythm as the web dialog's headings.
fn about_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(10.5)
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
}

pub fn paint_brand_strip(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let rect =
        egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, screen.min.y + 5.0));
    let t = ctx.input(|i| i.time);
    let pulse = 0.35 + 0.65 * (0.5 + 0.5 * (t * std::f64::consts::TAU / 2.4).sin());
    let alpha = (pulse * 255.0) as u8;
    let orange = egui::Color32::from_rgba_unmultiplied(BRAND.r(), BRAND.g(), BRAND.b(), alpha);
    let clear = egui::Color32::from_rgba_unmultiplied(BRAND.r(), BRAND.g(), BRAND.b(), 0);

    let (y0, y1) = (rect.top(), rect.bottom());
    let (xl, xc, xr) = (rect.left(), rect.center().x, rect.right());
    let v = |x: f32, y: f32, c: egui::Color32| egui::epaint::Vertex {
        pos: egui::pos2(x, y),
        uv: egui::epaint::WHITE_UV,
        color: c,
    };
    let mut mesh = egui::Mesh::default();
    mesh.vertices.extend([
        v(xl, y0, clear),
        v(xl, y1, clear),
        v(xc, y0, orange),
        v(xc, y1, orange),
        v(xr, y0, clear),
        v(xr, y1, clear),
    ]);
    mesh.indices.extend([0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);

    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("brand_strip"),
    ));
    painter.add(egui::Shape::mesh(mesh));
    ctx.request_repaint();
}

/// Draw the "Nearby" hosts as an orbit: this machine at the centre with a soft
/// glow and dashed ring, each discovered peer a node circling it (portal-style).
/// The nodes rotate slowly; hovering the area pauses them WHERE THEY ARE so a
/// node is easy to click, and moving off carries on from that angle rather than
/// snapping. `centre_label` names the local machine ("This PC" / "This Mac").
/// Returns the peer whose node was clicked this frame, if any.
/// Radians per second the Nearby ring turns at.
const ORBIT_SPEED: f64 = 0.35;

/// Longest step the ring may turn in one frame, in seconds of clock.
///
/// ⚠️ Load-bearing, not a tidy-up. While the pointer rests still over the orbit
/// egui has no reason to repaint, so no frame runs and the stored timestamp
/// goes stale; without this clamp the frame where the pointer LEAVES would
/// advance the phase by the whole paused interval in one step — reintroducing
/// the jump this exists to remove, only worse. It covers the app being
/// minimised or the machine sleeping for the same reason.
const ORBIT_MAX_STEP: f64 = 0.1;

/// Advance the Nearby ring's accumulated rotation by one frame.
///
/// `prev` is the `(phase, time)` kept from the last frame, `None` on the first.
/// Returns the pair to draw with and store. Hovering holds the phase exactly
/// where it is; releasing carries on from there, so neither entering nor
/// leaving the area moves a node.
fn advance_orbit(prev: Option<(f64, f64)>, now: f64, hovered: bool) -> (f64, f64) {
    let (phase, last) = prev.unwrap_or((0.0, now));
    let dt = (now - last).clamp(0.0, ORBIT_MAX_STEP);
    (if hovered { phase } else { phase + dt * ORBIT_SPEED }, now)
}

#[cfg(test)]
mod orbit_tests {
    use super::{advance_orbit, ORBIT_MAX_STEP, ORBIT_SPEED};

    /// The whole point: the ring must not move while the pointer is over it.
    /// The old code set the angle to 0 instead, so every node jumped to a fixed
    /// spot on hover and the one you were reaching for moved out from under you.
    #[test]
    fn hovering_holds_the_phase_exactly() {
        let (p0, _) = advance_orbit(None, 100.0, false);
        let (p1, t1) = advance_orbit(Some((p0, 100.0)), 100.05, false);
        assert!(p1 > p0, "it should turn while not hovered");

        let mut held = (p1, t1);
        for step in 1..=20 {
            held = advance_orbit(Some(held), 100.05 + f64::from(step) * 0.016, true);
            assert_eq!(held.0, p1, "frame {step} moved while hovered");
        }
    }

    /// And letting go must continue from where it stopped, not from wherever the
    /// wall clock reached meanwhile — the second half of the same jump.
    #[test]
    fn releasing_continues_from_the_held_angle() {
        let held = (1.234_f64, 500.0_f64);
        // Five seconds of hovering, then one frame with the pointer gone.
        let paused = advance_orbit(Some(held), 505.0, true);
        assert_eq!(paused.0, held.0);
        let (after, _) = advance_orbit(Some(paused), 505.016, false);
        let step = after - held.0;
        assert!(step > 0.0 && step < 0.01, "resumed with a jump of {step} rad");
    }

    /// A frame after a long gap (no repaints while hovering still, a minimised
    /// window, a sleeping machine) turns by the clamp, never by the whole gap.
    #[test]
    fn a_long_gap_is_clamped_to_one_step() {
        let (after, _) = advance_orbit(Some((0.0, 0.0)), 3_600.0, false);
        assert!((after - ORBIT_MAX_STEP * ORBIT_SPEED).abs() < 1e-12, "{after}");
    }

    /// A clock that goes backwards must not wind the ring backwards.
    #[test]
    fn time_going_backwards_does_not_rewind() {
        let (after, _) = advance_orbit(Some((2.0, 10.0)), 9.0, false);
        assert_eq!(after, 2.0);
    }
}

pub fn nearby_orbit(
    ui: &mut egui::Ui,
    peers: &[extender_discovery::DiscoveredPeer],
    centre_label: &str,
) -> Option<extender_discovery::DiscoveredPeer> {
    let width = ui.available_width();
    let height = 210.0_f32;
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let centre = rect.center();
    let radius = (height * 0.34).min(width * 0.3);

    let dark = ui.visuals().dark_mode;
    let ink = if dark { egui::Color32::from_gray(220) } else { egui::Color32::from_gray(40) };
    let muted = if dark { egui::Color32::from_gray(130) } else { egui::Color32::from_gray(140) };
    let card = ui.visuals().extreme_bg_color;

    // Dashed orbit ring.
    let ring_segments = 44;
    for i in 0..ring_segments {
        if i % 2 != 0 {
            continue; // gaps make the dashes
        }
        let a0 = std::f32::consts::TAU * (i as f32) / (ring_segments as f32);
        let a1 = std::f32::consts::TAU * (i as f32 + 1.0) / (ring_segments as f32);
        painter.line_segment(
            [
                centre + radius * egui::vec2(a0.cos(), a0.sin()),
                centre + radius * egui::vec2(a1.cos(), a1.sin()),
            ],
            egui::Stroke::new(1.2_f32, muted.gamma_multiply(0.5)),
        );
    }

    // Pulsing glow behind the centre.
    let t_now = ui.input(|i| i.time);
    let t = t_now as f32;
    let pulse = 0.5 + 0.5 * (t * 1.6).sin();
    let glow = egui::Color32::from_rgba_unmultiplied(BRAND.r(), BRAND.g(), BRAND.b(), (26.0 + 20.0 * pulse) as u8);
    painter.circle_filled(centre, 34.0 + 5.0 * pulse, glow);

    // Centre node: this machine.
    painter.circle_filled(centre, 26.0, card);
    painter.circle_stroke(centre, 26.0, egui::Stroke::new(1.5_f32, BRAND));
    painter.text(centre - egui::vec2(0.0, 4.0), egui::Align2::CENTER_CENTER, "🖥", egui::FontId::proportional(20.0), ink);
    painter.text(centre + egui::vec2(0.0, 15.0), egui::Align2::CENTER_CENTER, centre_label, egui::FontId::proportional(9.0), muted);

    // Orbiting peer nodes. A slow global rotation, evenly spread; pause on hover
    // so a moving node stays clickable.
    //
    // ⚠️ The rotation is an ACCUMULATED phase, not `time * speed`. It used to be
    // `if hovered { 0.0 } else { t * 0.35 }`, which does pause the nodes — at
    // angle zero. Every node jumped to a fixed spot the moment the pointer
    // entered, and jumped again to wherever the clock had got to when it left,
    // so the one you were reaching for was never the one you ended up over.
    // Accumulating instead means hovering freezes the ring in place and letting
    // go carries on from there, with no discontinuity either way.
    let hovered_area = ui.rect_contains_pointer(rect);
    let spin_id = ui.id().with("orbit_phase");
    let prev = ui.data_mut(|d| d.get_temp::<(f64, f64)>(spin_id));
    let (phase, _) = advance_orbit(prev, t_now, hovered_area);
    ui.data_mut(|d| d.insert_temp(spin_id, (phase, t_now)));
    let spin = phase as f32; // radians
    let mut clicked = None;
    let node_r = 22.0;

    for (i, peer) in peers.iter().enumerate() {
        let angle = spin + std::f32::consts::TAU * (i as f32) / (peers.len() as f32) - std::f32::consts::FRAC_PI_2;
        let pos = centre + radius * egui::vec2(angle.cos(), angle.sin());
        let node_rect = egui::Rect::from_center_size(pos, egui::vec2(node_r * 2.0, node_r * 2.0));
        let id = ui.id().with(("orbit_peer", i));
        let resp = ui.interact(node_rect, id, egui::Sense::click());
        let hot = resp.hovered();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        painter.circle_filled(pos, node_r, card);
        painter.circle_stroke(pos, node_r, egui::Stroke::new(if hot { 2.0_f32 } else { 1.2_f32 }, if hot { BRAND } else { muted }));
        painter.text(pos - egui::vec2(0.0, 3.0), egui::Align2::CENTER_CENTER, "📡", egui::FontId::proportional(16.0), ink);

        // Label pill under the node — the name, plus the address on hover.
        let name = truncate_label(&peer.name, 16);
        painter.text(
            pos + egui::vec2(0.0, node_r + 9.0),
            egui::Align2::CENTER_CENTER,
            &name,
            egui::FontId::proportional(11.0),
            ink,
        );
        if hot {
            painter.text(
                pos + egui::vec2(0.0, node_r + 22.0),
                egui::Align2::CENTER_CENTER,
                format!("{}:{}  ·  click to connect", peer.addr, peer.port),
                egui::FontId::proportional(9.5),
                muted,
            );
            resp.clone().on_hover_text(format!("Connect to {} ({}:{})", peer.name, peer.addr, peer.port));
        }
        if resp.clicked() {
            clicked = Some(peer.clone());
        }
    }

    // Keep the animation going while nothing else is repainting.
    if !hovered_area {
        ui.ctx().request_repaint();
    }
    clicked
}

/// The link in the connect QR. ⚠️ Nothing secret goes before the `#`: a phone
/// without the app opens this as a web page, and the server receives everything
/// up to there. So the PIN and the Wi-Fi password ride in the fragment, which
/// browsers keep to themselves. (Until 2027 the PIN was in the query; the phone
/// apps and the web page read both.)
pub fn connect_url(host: &str, pin: u32, wifi: Option<WifiQr<'_>>) -> String {
    let (ip, port) = host.rsplit_once(':').unwrap_or((host, "9000"));
    let mut s = format!(
        "https://opensource.unisim.co.uk/screens/connect?host={}&port={}#pin={:04}",
        pe(ip),
        pe(port),
        pin,
    );
    if let Some(wifi) = wifi {
        s.push_str("&ssid=");
        s.push_str(&pe(wifi.ssid));
        s.push_str("&auth=");
        s.push_str(&pe(wifi.auth));
        if let Some(p) = wifi.password {
            s.push_str("&pass=");
            s.push_str(&pe(p));
        }
    }
    s
}

#[derive(Clone, Copy)]
pub enum DeviceKind {
    Windows,
    Mac,
    Android,
    Ios,
    Laptop,
    Other,
}

impl DeviceKind {
    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "windows" => Self::Windows,
            "macos" => Self::Mac,
            "android" => Self::Android,
            "ios" => Self::Ios,
            _ => Self::Other,
        }
    }
}

/// Draw a small monochrome device glyph inline in the current layout. Returns the
/// (clickable) response so callers can make it interactive.
pub fn device_icon(ui: &mut egui::Ui, kind: DeviceKind, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let p = ui.painter();
    let color = egui::Color32::from_rgb(55, 55, 70);
    let stroke = egui::Stroke::new((size * 0.07).max(1.2), color);
    let at = |fx: f32, fy: f32| rect.min + egui::vec2(fx * size, fy * size);
    let r = |fx: f32, fy: f32, fw: f32, fh: f32| {
        egui::Rect::from_min_size(at(fx, fy), egui::vec2(fw * size, fh * size))
    };

    match kind {
        DeviceKind::Windows => {
            let gap = 0.10;
            let cell = (1.0 - gap) / 2.0;
            for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                p.rect_filled(
                    r(cx * (cell + gap), cy * (cell + gap), cell, cell),
                    1.0,
                    color,
                );
            }
        }
        DeviceKind::Laptop => {
            p.rect_stroke(r(0.15, 0.14, 0.70, 0.50), 1.0, stroke);
            p.rect_filled(r(0.06, 0.66, 0.88, 0.10), 2.0, color); // base bar
        }
        DeviceKind::Mac => {
            p.rect_stroke(r(0.12, 0.10, 0.76, 0.52), 2.0, stroke); // monitor
            p.rect_filled(r(0.45, 0.62, 0.10, 0.12), 0.0, color); // neck
            p.rect_filled(r(0.30, 0.74, 0.40, 0.06), 1.0, color); // foot
        }
        DeviceKind::Android => {
            p.line_segment([at(0.33, 0.12), at(0.40, 0.27)], stroke); // antennae
            p.line_segment([at(0.67, 0.12), at(0.60, 0.27)], stroke);
            p.rect_filled(
                r(0.25, 0.27, 0.50, 0.46),
                egui::Rounding { nw: size * 0.22, ne: size * 0.22, sw: 0.0, se: 0.0 },
                color,
            );
            p.circle_filled(at(0.40, 0.41), size * 0.035, egui::Color32::WHITE); // eyes
            p.circle_filled(at(0.60, 0.41), size * 0.035, egui::Color32::WHITE);
        }
        DeviceKind::Ios => {
            p.rect_stroke(r(0.30, 0.10, 0.40, 0.80), size * 0.12, stroke); // phone
            p.line_segment([at(0.43, 0.82), at(0.57, 0.82)], stroke); // home bar
        }
        DeviceKind::Other => {
            p.rect_stroke(r(0.15, 0.18, 0.70, 0.52), 2.0, stroke); // generic monitor
            p.rect_filled(r(0.38, 0.74, 0.24, 0.06), 1.0, color);
        }
    }
    response
}

/// Bind the first free port at or after `start`, so the host "just works" even
/// when the default port is taken. Returns the bound listener and its port.
pub fn first_free_port(start: u16) -> Option<(TcpListener, u16)> {
    (start..start.saturating_add(50))
        .find_map(|port| TcpListener::bind(("0.0.0.0", port)).ok().map(|l| (l, port)))
}

/// Listen on `port`. `ours` says this host was listening there until just now:
/// its accept loop takes up to a tenth of a second to let the port go, so wait
/// for it. Without that a restart moved to another port, which left every saved
/// computer's address out of date, or failed outright on a port you had chosen.
pub fn listen_on(port: u16, ours: bool) -> std::io::Result<TcpListener> {
    let started = std::time::Instant::now();
    loop {
        match TcpListener::bind(("0.0.0.0", port)) {
            Err(e)
                if ours
                    && e.kind() == std::io::ErrorKind::AddrInUse
                    && started.elapsed() < std::time::Duration::from_millis(600) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_waits_for_its_own_port() {
        let old = TcpListener::bind(("0.0.0.0", 0)).unwrap();
        let port = old.local_addr().unwrap().port();
        assert!(listen_on(port, false).is_err(), "somebody else's port is not waited for");
        let letting_go = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(old);
        });
        assert_eq!(listen_on(port, true).unwrap().local_addr().unwrap().port(), port);
        letting_go.join().unwrap();
    }

    #[test]
    fn pe_encodes_reserved_keeps_unreserved() {
        assert_eq!(pe("a b/c?d=e&f"), "a%20b%2Fc%3Fd%3De%26f");
        assert_eq!(pe("Safe-1._~"), "Safe-1._~");
    }

    /// The regression: a clock-seeded PIN took 9 values on macOS (µs clock) and
    /// 90 on Windows (100 ns). 2,000 draws from 9,000 PINs should give ~1,800
    /// distinct values; the clock version gave 9.
    #[test]
    fn gen_pin_is_four_digits_and_not_clock_quantised() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..2000 {
            let pin = gen_pin();
            assert!((1000..10000).contains(&pin), "{pin}");
            seen.insert(pin);
        }
        assert!(seen.len() > 1000, "only {} distinct PINs in 2000 draws", seen.len());
    }

    #[test]
    fn own_pin_takes_exactly_four_digits() {
        assert_eq!(parse_own_pin("2468"), Ok(2468));
        // Leading zeros are a real PIN; the URL and the clients pad to four.
        assert_eq!(parse_own_pin(" 0042 "), Ok(42));
        for bad in ["", "123", "12345", "12a4", "-123", "+123", "１２３４"] {
            assert!(parse_own_pin(bad).is_err(), "{bad:?} was accepted");
        }
    }

    /// `pin == 0` is "no pairing" on the wire, so accepting 0000 would switch the
    /// host's PIN check off while the window said a PIN was set.
    #[test]
    fn own_pin_refuses_0000() {
        assert!(parse_own_pin("0000").is_err());
    }

    #[test]
    fn startup_pin_uses_own_pin_else_a_fresh_one() {
        assert_eq!(startup_pin(Some(2468)), 2468);
        assert_eq!(startup_pin(Some(42)), 42);
        for stored in [None, Some(0), Some(10_000), Some(u32::MAX)] {
            let pin = startup_pin(stored);
            assert!((1000..10000).contains(&pin), "{stored:?} -> {pin}");
        }
    }

    #[test]
    fn gen_room_code_is_six_unambiguous_chars() {
        const ALPHABET: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        for _ in 0..200 {
            let code = gen_room_code();
            assert_eq!(code.chars().count(), 6, "code {code} not 6 chars");
            for c in code.chars() {
                assert!(ALPHABET.contains(c), "code {code} has ambiguous/invalid char {c}");
            }
        }
    }

    #[test]
    fn truncate_label_keeps_short_ellipsizes_long() {
        assert_eq!(truncate_label("DESKTOP-1", 16), "DESKTOP-1");
        assert_eq!(truncate_label("exactly-sixteen!", 16), "exactly-sixteen!");
        assert_eq!(truncate_label("a-very-long-machine-name", 16), "a-very-long-mac…");
        // Counts chars, not bytes (a multibyte name isn't split mid-codepoint).
        assert_eq!(truncate_label("café-münchen-server", 8), "café-mü…");
    }

    #[test]
    fn connect_url_keeps_every_secret_after_the_hash() {
        let w = WifiQr { ssid: "My Net", password: Some("p@ss"), auth: "WPA" };
        let p = connect_url("10.0.0.5:9100", 1234, Some(w));
        assert!(p.starts_with("https://opensource.unisim.co.uk/screens/connect?"), "{p}");
        // Only the host's address is server-visible (in the query, before the '#').
        let (query, frag) = p.split_once('#').expect("a fragment carrying the PIN and Wi-Fi creds");
        assert!(query.contains("host=10.0.0.5"), "{p}");
        assert!(query.contains("port=9100"), "{p}");
        assert!(!query.contains("pin") && !query.contains("1234"), "PIN leaked into the query: {p}");
        // The Wi-Fi password must NOT be in the server-visible query.
        assert!(!query.contains("ssid="), "ssid leaked into the query: {p}");
        assert!(!query.contains("pass="), "Wi-Fi password leaked into the query: {p}");
        // They ride in the fragment instead (kept client-side by browsers).
        assert!(frag.starts_with("pin=1234&"), "{p}");
        assert!(frag.contains("ssid=My%20Net"), "{p}");
        assert!(frag.contains("pass=p%40ss"), "{p}");
        assert!(frag.contains("auth=WPA"), "{p}");
    }

    #[test]
    fn connect_url_open_network_omits_pass() {
        let w = WifiQr { ssid: "Cafe", password: None, auth: "nopass" };
        let p = connect_url("192.168.0.2:9000", 7, Some(w));
        assert!(p.contains("#pin=0007&ssid=Cafe"), "{p}");
        assert!(!p.contains("pass="), "{p}");
    }

    #[test]
    fn connect_url_without_wifi_still_hides_the_pin() {
        let p = connect_url("192.168.0.2:9000", 42, None);
        assert_eq!(
            p,
            "https://opensource.unisim.co.uk/screens/connect?host=192.168.0.2&port=9000#pin=0042"
        );
    }

    /// `from_tag` never yields `Laptop` — it is a glyph the Windows host picks
    /// directly for "this PC". Pinned so the variant is not mistaken for a
    /// platform tag and "helpfully" wired into the match.
    #[test]
    fn from_tag_maps_known_platforms_and_never_laptop() {
        assert!(matches!(DeviceKind::from_tag("windows"), DeviceKind::Windows));
        assert!(matches!(DeviceKind::from_tag("macos"), DeviceKind::Mac));
        assert!(matches!(DeviceKind::from_tag("android"), DeviceKind::Android));
        assert!(matches!(DeviceKind::from_tag("ios"), DeviceKind::Ios));
        assert!(matches!(DeviceKind::from_tag("linux"), DeviceKind::Other));
        assert!(matches!(DeviceKind::from_tag(""), DeviceKind::Other));
    }
}
