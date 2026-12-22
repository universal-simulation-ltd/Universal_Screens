//! "A newer version is out" (`Docs_UNI_SIM/desktop-apps.md` rule 1.17, James
//! 2026-12-22: "Notice + one-click download"). Nothing installs by itself.
//!
//! Once per launch the host fetches the download site's `latest.json`, the
//! same feed the downloads.unisim.co.uk listing reads (`version`, `url`, and a
//! `files` array). If its version is newer than this build, the home screen
//! shows a card with a Download button for this platform's installer. The
//! request carries nothing about the person or the PC beyond what any web
//! request does; About and PRIVACY.md say so.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use crate::look;

/// The feed. Served `no-cache` by the downloads-site Worker.
pub const FEED: &str = "https://downloads.unisim.co.uk/universal-screens/latest.json";

/// The version as people see it: two parts (suite rule, "Versions are x.x"),
/// so Cargo's required `0.5.0` reads `0.5`. A real third part stays.
pub fn short_version(v: &str) -> &str {
    match v.strip_suffix(".0") {
        Some(s) if s.matches('.').count() == 1 => s,
        _ => v,
    }
}

fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.trim().parse().unwrap_or(0)).collect()
}

/// Whether `latest` is a later version than `current`, part by part, a
/// missing part counting as 0 (so `0.5` is newer than `0.4.9`, and `0.5`
/// equals `0.5.0`).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parts(latest), parts(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Every string value of `"name"` in a JSON text, in order. The feed is small
/// and flat enough that this beats a JSON dependency in the hosts (account.rs
/// makes the same call).
fn strings(body: &str, name: &str) -> Vec<String> {
    let key = format!("\"{name}\"");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = body[from..].find(&key) {
        let at = from + i + key.len();
        from = at;
        let Some(rest) = body[at..].trim_start().strip_prefix(':') else { continue };
        let Some(rest) = rest.trim_start().strip_prefix('"') else { continue };
        let mut s = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => s.extend(chars.next()),
                _ => s.push(c),
            }
        }
        out.push(s);
    }
    out
}

/// A newer version on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    /// As the feed writes it (`0.5`).
    pub version: String,
    /// This platform's installer, or the download folder if the feed has none.
    pub url: String,
}

/// Read the feed: the update, if it is newer than `current`. `ext` picks this
/// platform's file (`.exe`, `.dmg`, `.AppImage`).
pub fn parse(body: &str, current: &str, ext: &str) -> Option<Update> {
    let version = strings(body, "version").into_iter().next()?;
    if !is_newer(&version, current) {
        return None;
    }
    let urls = strings(body, "url");
    let url = urls
        .iter()
        .find(|u| u.to_ascii_lowercase().ends_with(&ext.to_ascii_lowercase()))
        .or_else(|| urls.first())?
        .clone();
    Some(Update { version, url })
}

/// The card on the home screen. Keep one in the app and call [`ui`] where the
/// card should sit.
#[derive(Default)]
pub struct UpdateNotice {
    found: Arc<Mutex<Option<Update>>>,
    started: bool,
    dismissed: bool,
}

impl UpdateNotice {
    /// Start the check (once), and draw the card if a newer version is out.
    /// `current` is this build's version (`env!("CARGO_PKG_VERSION")`), `ext`
    /// this platform's installer extension.
    pub fn ui(&mut self, ui: &mut egui::Ui, current: &'static str, ext: &'static str) {
        if !self.started {
            self.started = true;
            let found = Arc::clone(&self.found);
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let body = ureq::get(FEED)
                    .timeout(Duration::from_secs(10))
                    .call()
                    .ok()
                    .and_then(|r| r.into_string().ok());
                if let Some(update) = body.and_then(|b| parse(&b, current, ext)) {
                    if let Ok(mut f) = found.lock() {
                        *f = Some(update);
                    }
                    ctx.request_repaint();
                }
            });
        }
        if self.dismissed {
            return;
        }
        let Some(update) = self.found.lock().ok().and_then(|f| f.clone()) else { return };
        let dark = ui.visuals().dark_mode;
        look::card(ui, |ui| {
            ui.label(
                egui::RichText::new(format!("Universal Screens {} is out", update.version))
                    .font(look::bold(15.0))
                    .color(look::ink(dark)),
            );
            ui.label(
                egui::RichText::new(format!(
                    "You have {}. Download the new one and run it; your settings and paired devices stay.",
                    short_version(current)
                ))
                .size(12.5)
                .color(look::muted(dark)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if look::button(ui, "Download", look::Rank::Primary).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&update.url));
                }
                if look::button(ui, "Not now", look::Rank::Quiet).clicked() {
                    self.dismissed = true;
                }
            });
        });
        ui.add_space(8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED_0_5: &str = r#"{
  "version": "0.5",
  "url": "https://downloads.unisim.co.uk/universal-screens/",
  "notes": "Say \"hi\".",
  "files": [
    { "url": "https://downloads.unisim.co.uk/universal-screens/UniversalScreens-Setup-0.5.exe", "size": 1 },
    { "url": "https://downloads.unisim.co.uk/universal-screens/UniversalScreens-0.5.dmg", "size": 2 },
    { "url": "https://downloads.unisim.co.uk/universal-screens/UniversalScreens-0.5-x86_64.AppImage", "size": 3 }
  ]
}"#;

    #[test]
    fn versions_compare_part_by_part() {
        assert!(is_newer("0.5", "0.4.9"));
        assert!(is_newer("0.10", "0.9"));
        assert!(!is_newer("0.5", "0.5.0"));
        assert!(!is_newer("0.4.9", "0.5.0"));
        assert!(is_newer("1.0", "0.99.99"));
    }

    #[test]
    fn the_shown_version_has_two_parts() {
        assert_eq!(short_version("0.5.0"), "0.5");
        assert_eq!(short_version("0.4.9"), "0.4.9");
        assert_eq!(short_version("1.0"), "1.0");
    }

    #[test]
    fn each_platform_gets_its_own_installer() {
        let u = parse(FEED_0_5, "0.4.9", ".exe").unwrap();
        assert_eq!(u.version, "0.5");
        assert!(u.url.ends_with("Setup-0.5.exe"));
        assert!(parse(FEED_0_5, "0.4.9", ".dmg").unwrap().url.ends_with(".dmg"));
        assert!(parse(FEED_0_5, "0.4.9", ".AppImage").unwrap().url.ends_with(".AppImage"));
    }

    #[test]
    fn the_same_or_an_older_feed_shows_nothing() {
        assert_eq!(parse(FEED_0_5, "0.5.0", ".exe"), None);
        assert_eq!(parse(FEED_0_5, "0.6.0", ".exe"), None);
        assert_eq!(parse("not json", "0.4.9", ".exe"), None);
    }

    /// The live feed, read the way the host reads it. Network, so ignored:
    /// `cargo test -p extender-host-ui -- --ignored the_live_feed`.
    #[test]
    #[ignore]
    fn the_live_feed_offers_an_older_build_its_installer() {
        let body = ureq::get(FEED).timeout(Duration::from_secs(20)).call().unwrap().into_string().unwrap();
        let u = parse(&body, "0.0.1", ".exe").expect("the feed names a version newer than 0.0.1");
        assert!(u.url.starts_with("https://downloads.unisim.co.uk/universal-screens/UniversalScreens-Setup-"), "{}", u.url);
        assert!(u.url.ends_with(".exe"));
    }

    #[test]
    fn a_platform_missing_from_the_feed_gets_the_folder() {
        let u = parse(FEED_0_5, "0.4.9", ".deb").unwrap();
        assert_eq!(u.url, "https://downloads.unisim.co.uk/universal-screens/");
    }
}
