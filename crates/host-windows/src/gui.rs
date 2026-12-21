//! The host control window (GUI mode). Aimed at a non-technical user: on launch
//! it starts listening on the first free port and shows the address + branded QR
//! to use on the phone. It also shows this PC's identity and a list of recent
//! connections, each tagged with the device's platform icon. Settings and the
//! rarer things (theme, port, auto-connect, security, the knowledge base, About)
//! live in the Tune this app window; menus open their parts on a click.

use std::net::{TcpListener, UdpSocket};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIcon, SendMessageW, WM_SETICON};

use crate::background;
use crate::{serve_loop, HostEvent};
use extender_host_ui::{easy_connect_in_use, show_easy_connect_question, BackgroundPrefs, BACKGROUND_KEY};
use extender_host_ui::look::{self, Icon, Rank};

// The window chrome and helpers this host shares with the macOS one. See that
// crate's docs for what deliberately stays forked (HostApp, RecentConn,
// best_lan_ip) and why APP_VERSION must not move.
use extender_host_ui::{
    account_menu_row, show_account_window, UserAccount,
    show_knowledge_window, KnowledgeReader, KB_LANGUAGE_KEY,
    about_panel, connect_url, device_icon, first_free_port, gen_pin,
    paint_brand_strip, platform_display, platform_tag, sep_dot, startup_pin, style_navbar,
    DeviceKind, OwnPinChange, OwnPinEditor, BASE_PORT, CHANGELOG, CHANGELOG_URL,
    OPENSOURCE_ROOT, OPENSOURCE_URL, OWN_PIN_KEY, RECENT_MAX, SIBLING_APPS, VIEWER_KEY,
};

/// This app's version, surfaced in the changelog popup.
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");


/// Launch the host window. Detaches the inherited console so a double-click (or
/// `cargo run` with no args) doesn't leave a stray terminal behind.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let _ = windows::Win32::System::Console::FreeConsole();
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([440.0, 720.0])
        // Keep a real title so the taskbar button / hover shows the name; the
        // caption *text* is then painted the same colour as the caption fill (in
        // set_title_bar) so it's invisible in the header, and the small caption
        // icon is blanked in update() — leaving just clean window chrome.
        .with_title("Universal Screens");
    if let Some(rgba) = crate::qr::app_icon_rgba(64) {
        viewport = viewport.with_icon(egui::IconData { rgba, width: 64, height: 64 });
    }
    // Started at sign-in for easy connect: serve, minimised to the taskbar.
    let in_background = extender_host_ui::started_in_background();
    if in_background {
        viewport = viewport.with_visible(false);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Universal Screens Host",
        options,
        Box::new(move |cc| {
            let mut app = HostApp::new(cc);
            // "Easy connect was used" as a Windows notification too.
            crate::notify::init();
            // Keep the Run value in step: the app may have moved, or easy
            // connect been switched off while it was not running.
            app.sync_sign_in();
            if in_background {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            }
            if app.auto_connect || in_background {
                app.start(&cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string().into())
}

/// A remembered client connection (most-recent first), for the GUI list.
#[derive(Clone, Serialize, Deserialize)]
struct RecentConn {
    /// Lowercase platform tag: "windows" | "macos" | "linux" | "android" | "ios".
    platform: String,
    /// The client's IP (port stripped).
    peer: String,
}

struct HostApp {
    /// Signing in is optional and identity-only on a host: there is no saved
    /// list here to follow an account (see host-ui/account.rs).
    account: UserAccount,
    auto_connect: bool,
    /// Theme override: None = follow the OS, Some(true) = dark, Some(false) = light.
    dark_mode: Option<bool>,
    /// 4-digit pairing code a client must present to connect — your own, or
    /// this start's random one.
    pin: u32,
    /// "Use my own PIN": kept across restarts when set; `None` (the default)
    /// means a fresh PIN every start. See host-ui's `OwnPinEditor`.
    own_pin: Option<u32>,
    own_pin_editor: OwnPinEditor,
    /// Actions ▸ "Use my own PIN" opened in place (a click, never a hover).
    own_pin_open: bool,
    /// The Tune this app window: theme, language, connecting, security and
    /// the rarer things, as the web apps' (James, 2026-12-21).
    tune_open: bool,
    /// Tune ▸ Security's and ▸ About this app's folds.
    tune_security_open: bool,
    tune_about_open: bool,
    /// "Paired devices": who reconnects without the PIN, and Forget. See
    /// host-ui's `pairing` module.
    paired_panel: extender_host_ui::PairedDevicesPanel,
    /// Keep running on the taskbar with the window closed, and start at
    /// sign-in, while a device has easy connect (host-ui's `background`).
    background: BackgroundPrefs,
    /// Tune this app ▸ Knowledge base. The articles are the shared ones in
    /// `apps/web/knowledge/`, embedded by host-ui.
    knowledge: KnowledgeReader,
    /// Reveal the "This PC: …" detail (toggled by clicking the OS icon).
    show_pc_info: bool,
    /// Last theme we painted the title bar for (re-applied on change).
    caption_dark: Option<bool>,
    port: String,
    running: bool,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    /// Who is connected right now, each with a Disconnect button.
    sessions: extender_host_ui::Sessions,
    recent: Arc<Mutex<Vec<RecentConn>>>,
    address: Option<String>,
    /// The UNI·SIM mark, lazily uploaded for the navbar changelog icon + QR.
    logo: Option<egui::TextureHandle>,
    /// The Universal Screens app icon, lazily uploaded for the navbar product logo.
    app_logo: Option<egui::TextureHandle>,
    /// The signed-out profile disc — painted once, then cached like the logos.
    avatar: Option<egui::TextureHandle>,
    /// This PC's current Wi-Fi network (for the "join this network" step), if any.
    wifi: Option<crate::wifi::WifiInfo>,
    /// The Wi-Fi join QR, lazily built from `wifi`.
    wifi_qr: Option<egui::TextureHandle>,
    /// The one-scan combined QR (join Wi-Fi + connect), for the app's scanner.
    combined_qr: Option<egui::TextureHandle>,
    /// Reveal the Wi-Fi password (toggled by clicking the masked value).
    wifi_show_password: bool,
    /// Reveal the pairing PIN (toggled by clicking it); it's in the QR regardless.
    show_pin: bool,
    /// Whether an inbound firewall rule for the port exists (checked on start);
    /// None until the host first listens.
    firewall_ok: Option<bool>,
    /// "Remote access": the shared panel (host-ui `remote`), which mints a code,
    /// dials the rendezvous and drops the code when the session ends.
    remote: extender_host_ui::RemoteAccessPanel,
    /// LAN peers discovered via UDP multicast beacon (PC → PC / PC → Mac).
    discovered_peers: Arc<Mutex<Vec<crate::discovery::DiscoveredPeer>>>,
    /// "Show another computer here": runs the desktop client installed beside
    /// this exe to watch another host, or to be its second screen (host-ui
    /// `viewer`). Clicking a Nearby computer fills it in.
    viewer: extender_host_ui::ViewerPanel,
    /// Stop flag for the always-on listener thread (set only when the app exits).
    listener_stop: Arc<AtomicBool>,
    /// Our own LAN IP, shared with the listener so it can filter out our beacon.
    own_ip: Arc<Mutex<Option<String>>>,
    /// Stop flag for the beacon sender (set in stop(), started fresh in start()).
    beacon_stop: Arc<AtomicBool>,
    /// DNS-SD advertisement (`_usscreens._tcp`) so phones can browse for this
    /// host — registered while serving, withdrawn in stop()/on_exit().
    mdns_ad: Option<crate::discovery::MdnsAd>,
    /// The connection QR the user tapped to enlarge for easier scanning (None =
    /// not enlarged). `qr_zoom_armed` guards against the very click that opened
    /// the overlay also closing it on the same frame.
    qr_zoom: Option<egui::TextureId>,
    qr_zoom_armed: bool,
    /// The app icon drawn large as the home screen's hero.
    hero_logo: Option<egui::TextureHandle>,
    /// Whether the "Advanced" fold is open, and whether it should scroll into
    /// view on the next frame (it was just opened, or a Nearby row filled it in).
    show_advanced: bool,
    reveal_advanced: bool,
}

impl HostApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Segoe UI for all text, with its semibold for headings and controls.
        look::install_fonts(&cc.egui_ctx);
        let storage = cc.storage;
        let recent: Vec<RecentConn> =
            storage.and_then(|s| eframe::get_value(s, "recent")).unwrap_or_default();
        // Your own PIN if you set one (Actions ▸ Use my own PIN), otherwise a
        // fresh one every start. ⚠️ The random PIN is deliberately no longer
        // saved: it was, as "pin_code", which kept a PIN that had been seen or
        // shared working forever. Old settings files still carry that key; it
        // is simply not read.
        let own_pin: Option<u32> =
            storage.and_then(|s| eframe::get_value::<Option<u32>>(s, OWN_PIN_KEY)).flatten();
        let pin = startup_pin(own_pin);
        // Restored if the user has signed in before (the refresh token from the
        // OS credential store, the address from `<config>/UniversalScreens/
        // session.json`), and refreshed, on its own thread.
        let account = UserAccount::new();
        // Always-on LAN listener: nearby hosts appear even before this PC starts
        // serving, so a PC → PC / PC → Mac connection needs no QR scan.
        let discovered_peers = Arc::new(Mutex::new(Vec::new()));
        let listener_stop = Arc::new(AtomicBool::new(false));
        let own_ip: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        crate::discovery::start_listener(
            discovered_peers.clone(),
            listener_stop.clone(),
            cc.egui_ctx.clone(),
            own_ip.clone(),
        );
        Self {
            pin,
            own_pin,
            own_pin_editor: OwnPinEditor::default(),
            own_pin_open: false,
            tune_open: false,
            tune_security_open: false,
            tune_about_open: false,
            paired_panel: extender_host_ui::PairedDevicesPanel::default(),
            background: storage.and_then(|s| eframe::get_value(s, BACKGROUND_KEY)).unwrap_or_default(),
            knowledge: KnowledgeReader::with_language(
                storage.and_then(|s| eframe::get_value::<String>(s, KB_LANGUAGE_KEY)),
            ),
            show_pc_info: false,
            caption_dark: None,
            account,
            auto_connect: storage
                .and_then(|s| eframe::get_value(s, "auto_connect"))
                .unwrap_or(true),
            // Light until the person picks otherwise, as the phone apps open
            // (the suite rule, and the Mac host since 2026-12-17). A saved
            // choice, "follow the system" included, is kept.
            dark_mode: storage
                .and_then(|s| eframe::get_value::<Option<bool>>(s, "dark_mode"))
                .unwrap_or(Some(false)),
            port: storage.and_then(|s| eframe::get_value(s, "port")).unwrap_or_default(),
            running: false,
            stop: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new("Not started".to_owned())),
            sessions: extender_host_ui::Sessions::new(),
            recent: Arc::new(Mutex::new(recent)),
            address: None,
            logo: None,
            app_logo: None,
            avatar: None,
            wifi: crate::wifi::current_wifi(),
            wifi_qr: None,
            combined_qr: None,
            wifi_show_password: false,
            show_pin: false,
            firewall_ok: None,
            remote: extender_host_ui::RemoteAccessPanel::default(),
            discovered_peers,
            viewer: {
                // Size, scaling, side and keep-awake are kept between launches.
                let mut viewer = extender_host_ui::ViewerPanel::default();
                if let Some(prefs) = storage.and_then(|s| eframe::get_value(s, VIEWER_KEY)) {
                    viewer.set_prefs(prefs);
                }
                viewer
            },
            listener_stop,
            own_ip,
            beacon_stop: Arc::new(AtomicBool::new(true)), // starts in stopped state
            mdns_ad: None,
            qr_zoom: None,
            qr_zoom_armed: false,
            hero_logo: None,
            show_advanced: false,
            reveal_advanced: false,
        }
    }

    /// The enlarged-QR overlay: a dimmed backdrop with the tapped QR blown up as
    /// large as the window allows, centred, so it's easy to scan from a distance.
    /// A click anywhere (or Escape) closes it.
    fn show_qr_overlay(&mut self, ctx: &egui::Context) {
        let Some(tex) = self.qr_zoom else { return };
        let screen = ctx.screen_rect();
        // As big as fits (leaving a margin), clamped so it never gets silly.
        let side = (screen.width().min(screen.height()) - 72.0).clamp(220.0, 560.0);
        egui::Area::new(egui::Id::new("qr_zoom_area"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                // Dim the whole window on *this* layer first, so the card below is
                // drawn on top of it (same-layer z-order follows draw order — a
                // separate backdrop layer can sort above the Area instead).
                ui.ctx()
                    .layer_painter(ui.layer_id())
                    .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(210));

                egui::Frame::none()
                    .fill(egui::Color32::WHITE)
                    .rounding(18.0)
                    .inner_margin(egui::Margin::same(16.0))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add(
                                egui::Image::from_texture(egui::load::SizedTexture::new(
                                    tex,
                                    egui::vec2(side, side),
                                ))
                                .rounding(12.0),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Tap anywhere to close")
                                    .color(egui::Color32::from_gray(110))
                                    .size(13.0),
                            );
                        });
                    });
            });

        if !self.qr_zoom_armed {
            // Skip the frame that opened it, so the opening click isn't also read
            // as the closing click.
            self.qr_zoom_armed = true;
            return;
        }
        if ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape)) {
            self.qr_zoom = None;
        }
    }

    /// Start at sign-in exactly when a device has easy connect and that has
    /// not been switched off. Called at start and after every change. Only the
    /// installed app touches the Run key: a `cargo run` build lives in `target\`.
    fn sync_sign_in(&self) {
        if !background::is_installed() {
            return;
        }
        let wanted = self.background.start_at_sign_in(easy_connect_in_use());
        if let Err(e) = background::set_start_at_sign_in(wanted) {
            eprintln!("could not change starting at sign-in ({e})");
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.stop();

        let bound = match self.port.trim() {
            "" => first_free_port(BASE_PORT),
            text => match text.parse::<u16>() {
                Ok(p) => match TcpListener::bind(("0.0.0.0", p)) {
                    Ok(listener) => Some((listener, p)),
                    Err(e) => {
                        *self.status.lock().unwrap() = format!("Could not use port {p}: {e}");
                        None
                    }
                },
                Err(_) => {
                    *self.status.lock().unwrap() = "Invalid port".to_owned();
                    None
                }
            },
        };
        let Some((listener, port)) = bound else {
            return;
        };

        self.stop = Arc::new(AtomicBool::new(false));
        *self.status.lock().unwrap() = "Waiting for your phone…".to_owned();
        let stop = self.stop.clone();
        let status = self.status.clone();
        let recent = self.recent.clone();
        let ctx = ctx.clone();
        let pin = self.pin;
        let sessions = self.sessions.clone();
        thread::spawn(move || {
            serve_loop(&listener, &stop, pin, &sessions, &|event| {
                match event {
                    HostEvent::Waiting => {
                        *status.lock().unwrap() = "Waiting for your phone…".to_owned();
                    }
                    HostEvent::Connected { peer, platform } => {
                        let ip = peer.rsplit_once(':').map_or(peer.clone(), |(a, _)| a.to_owned());
                        let mut list = recent.lock().unwrap();
                        list.retain(|c| c.peer != ip);
                        list.insert(0, RecentConn { platform: platform_tag(platform).to_owned(), peer: ip });
                        list.truncate(RECENT_MAX);
                        *status.lock().unwrap() = format!("Connected: {peer}");
                    }
                    HostEvent::Disconnected(peer) => {
                        *status.lock().unwrap() = format!("{peer} disconnected, waiting…");
                    }
                    HostEvent::Error(msg) => *status.lock().unwrap() = msg,
                }
                ctx.request_repaint();
            });
            *status.lock().unwrap() = "Stopped".to_owned();
            ctx.request_repaint();
        });

        let ip = best_lan_ip().unwrap_or_else(|| "127.0.0.1".to_owned());
        self.address = Some(format!("{ip}:{port}"));
        // Re-read the network so the address/QR/Wi-Fi details reflect the current
        // connection (e.g. after switching to a phone hotspot and restarting).
        self.wifi = crate::wifi::current_wifi();
        self.wifi_qr = None;
        self.combined_qr = None;
        self.firewall_ok = Some(crate::firewall::rule_present(port));
        self.running = true;

        // Tell the listener our own IP so it can ignore our own beacons, then
        // start broadcasting so other hosts on the LAN can find this PC.
        *self.own_ip.lock().unwrap() = Some(ip.clone());
        self.beacon_stop.store(true, Ordering::Relaxed);
        let beacon_stop = Arc::new(AtomicBool::new(false));
        self.beacon_stop = beacon_stop.clone();
        crate::discovery::start_beacon(host_name(), port, beacon_stop);
        // And advertise over DNS-SD so the phone apps' host browsers (Android
        // NSD / iOS Bonjour) list this PC under their own "Nearby".
        self.mdns_ad = crate::discovery::advertise_mdns(&host_name(), port).ok();
    }

    /// Apply a change from the "Use my own PIN" editor, restarting a running
    /// listener so the new PIN is the one enforced.
    fn apply_own_pin(&mut self, change: OwnPinChange, ctx: &egui::Context) {
        match change {
            OwnPinChange::Set(pin) => {
                self.own_pin = Some(pin);
                self.pin = pin;
            }
            // Turning it off changes the PIN now, rather than leaving the one
            // you chose working until the next start.
            OwnPinChange::Cleared => {
                self.own_pin = None;
                self.pin = gen_pin();
            }
        }
        if self.running {
            self.start(ctx);
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.beacon_stop.store(true, Ordering::Relaxed);
        if let Some(ad) = self.mdns_ad.take() {
            ad.shutdown();
        }
        *self.own_ip.lock().unwrap() = None;
        self.running = false;
        self.address = None;
        self.combined_qr = None;
    }

    /// The home screen, laid out as the phone app's and the Mac host's (James,
    /// 2026-12-19: "make it look and feel more in keeping with the iPhone
    /// app"): a grouped grey page, the app icon and name as the hero, the code
    /// in a white card, small grey capitals over each group, and the rarer
    /// things folded under "Advanced". The look lives in host-ui's `look`.
    ///
    /// What only this host has stays: the plain Wi-Fi-join QR before hosting
    /// starts, a click on a QR to enlarge it, and the firewall fix, which comes
    /// up as its own card while inbound connections look blocked.
    fn show_connect(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;

        // Hero: the app icon (click: this PC's name), the name, what to do.
        ui.vertical_centered(|ui| {
            ui.add_space(18.0);
            if self.hero_logo.is_none() {
                if let Some(img) = crate::qr::app_icon_image(192) {
                    self.hero_logo = Some(ctx.load_texture("hero-logo", img, egui::TextureOptions::LINEAR));
                }
            }
            if let Some(id) = self.hero_logo.as_ref().map(egui::TextureHandle::id) {
                let resp = ui
                    .add(
                        egui::Image::from_texture(egui::load::SizedTexture::new(id, egui::vec2(88.0, 88.0)))
                            .rounding(20.0)
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Click to show this PC's name");
                if resp.clicked() {
                    self.show_pc_info = !self.show_pc_info;
                }
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Universal Screens").font(look::bold(28.0)).color(look::ink(dark)));
            if self.show_pc_info {
                ui.label(egui::RichText::new(format!("This PC: {}", host_name())).color(look::muted(dark)));
            }
            ui.add_space(2.0);
            ui.label(egui::RichText::new("Scan with your phone to connect").size(15.0).color(look::muted(dark)));
        });
        ui.add_space(14.0);

        // The code, in its own card. Which QR (if any) was clicked to enlarge
        // is applied after the card, once the borrow of `self.wifi` has ended.
        let mut zoom_clicked: Option<egui::TextureId> = None;
        look::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                if self.running && self.address.is_some() {
                    // The one-scan connect QR: in the app it joins this PC's
                    // Wi-Fi (when there is one) and connects; with a plain phone
                    // camera it lands on the page that offers the app.
                    if self.combined_qr.is_none() {
                        if let Some(addr) = &self.address {
                            let payload = connect_url(addr, self.pin, self.wifi.as_ref().map(crate::wifi::as_qr));
                            if let Some(image) = crate::qr::branded_qr_app(&payload) {
                                self.combined_qr =
                                    Some(ctx.load_texture("combined_qr", image, egui::TextureOptions::LINEAR));
                            }
                        }
                    }
                    if let Some(id) = self.combined_qr.as_ref().map(egui::TextureHandle::id) {
                        if qr_clickable(ui, id, 200.0) {
                            zoom_clicked = Some(id);
                        }
                    }
                } else {
                    // Not hosting yet: the Wi-Fi-join QR, if this PC is on Wi-Fi,
                    // and the one button that starts it.
                    if let Some(wifi) = &self.wifi {
                        if self.wifi_qr.is_none() {
                            if let Some(image) = crate::qr::branded_qr_app(&wifi.qr_payload()) {
                                self.wifi_qr =
                                    Some(ctx.load_texture("wifi_qr", image, egui::TextureOptions::LINEAR));
                            }
                        }
                        if let Some(id) = self.wifi_qr.as_ref().map(egui::TextureHandle::id) {
                            if qr_clickable(ui, id, 190.0) {
                                zoom_clicked = Some(id);
                            }
                        }
                        ui.label(egui::RichText::new("Scan to join this PC's Wi-Fi.").size(12.5).color(look::muted(dark)));
                        ui.add_space(8.0);
                    }
                    if !self.running {
                        if look::prominent_button(ui, "Start hosting").clicked() {
                            self.start(ctx);
                        }
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(self.status.lock().unwrap().clone())
                                .size(12.5)
                                .color(look::muted(dark)),
                        );
                    }
                }
                ui.add_space(8.0);
                // What the scan is FOR, and what to do on a phone without the
                // app: a stranger opening this window otherwise sees a code and
                // no reason to scan it (2026-10-05, first-run pass).
                ui.label(
                    egui::RichText::new(
                        "Your phone becomes a clicker, trackpad, remote control or second screen for this PC. \
                         No app yet? Scan with the phone's camera and it takes you there.",
                    )
                    .color(look::muted(dark)),
                );
            });
        });
        if let Some(tex) = zoom_clicked {
            self.qr_zoom = Some(tex);
            self.qr_zoom_armed = false;
        }

        // The usual reason a phone on Wi-Fi can't reach this PC, with its
        // one-click fix, up front while it applies.
        if self.running && self.firewall_ok == Some(false) {
            if let Some(port) = self
                .address
                .as_deref()
                .and_then(|a| a.rsplit_once(':'))
                .and_then(|(_, p)| p.parse::<u16>().ok())
            {
                look::group_label(ui, "Windows Firewall");
                look::card(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Windows Firewall may stop phones on Wi-Fi reaching this PC.")
                            .color(look::ink(dark)),
                    );
                    ui.add_space(8.0);
                    if look::button(ui, "Allow through the firewall", Rank::Primary).clicked() {
                        crate::firewall::request_allow(port);
                        self.firewall_ok = Some(true); // optimistic; UAC adds it
                    }
                });
            }
        }

        if let Some(wifi) = &self.wifi {
            look::group_label(ui, "Network");
            look::card(ui, |ui| {
                ui.label(egui::RichText::new(&wifi.ssid).font(look::bold(15.0)).color(look::ink(dark)));
                if let Some(masked) = wifi.masked_password() {
                    let shown = if self.wifi_show_password { wifi.password.clone().unwrap_or_default() } else { masked };
                    let hint = if self.wifi_show_password { "Click to hide" } else { "Click to reveal" };
                    let resp = ui
                        .add(
                            egui::Label::new(egui::RichText::new(format!("Password: {shown}")).color(look::muted(dark)))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(hint);
                    if resp.clicked() {
                        self.wifi_show_password = !self.wifi_show_password;
                    }
                } else {
                    ui.label(egui::RichText::new("Open network").color(look::muted(dark)));
                }
            });
        }

        // Nearby: other Universal Screens hosts on the network, as the phone
        // app lists them. A computer has no camera to scan with, so a click
        // fills it in under Advanced to show its screen here.
        let nearby = self.discovered_peers.lock().unwrap().clone();
        if !nearby.is_empty() {
            look::group_label(ui, "Nearby");
            for peer in &nearby {
                let addr = format!("{}:{}", peer.addr, peer.port);
                if look::row_card(ui, &addr, Icon::Nearby, &peer.name, &addr, Some("Show here")).clicked() {
                    self.viewer.choose(&peer.addr, peer.port);
                    self.show_advanced = true;
                    self.reveal_advanced = true;
                }
            }
        }

        // Typing it in, and who is connected.
        if self.running {
            if let Some(address) = self.address.clone() {
                look::group_label(ui, "Or type it in");
                look::card(ui, |ui| {
                    ui.label(egui::RichText::new(&address).font(look::bold(20.0)).color(look::ink(dark)));
                    // Masked until clicked (it is in the QR regardless).
                    let pin_text = if self.show_pin { format!("PIN {:04}", self.pin) } else { "PIN ••••".to_owned() };
                    let hint = if self.show_pin { "Click to hide" } else { "Click to reveal" };
                    let resp = ui
                        .add(
                            egui::Label::new(egui::RichText::new(pin_text).size(18.0).color(look::muted(dark)))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(hint);
                    if resp.clicked() {
                        self.show_pin = !self.show_pin;
                    }
                });
            }
            look::group_label(ui, "Connected now");
            look::card(ui, |ui| self.sessions.rows_ui(ui));
        }

        // "Advanced": the things most people never need, folded away, as on
        // the phone.
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if look::disclosure(ui, "Advanced", self.show_advanced).clicked() {
                self.show_advanced = !self.show_advanced;
                self.reveal_advanced = self.show_advanced;
            }
        });
        if self.show_advanced {
            let recent = self.recent.lock().unwrap().clone();
            if !recent.is_empty() {
                look::group_label(ui, "Recent connections");
                look::card(ui, |ui| {
                    for conn in recent.iter().take(3) {
                        ui.horizontal(|ui| {
                            device_icon(ui, DeviceKind::from_tag(&conn.platform), 18.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(platform_display(&conn.platform))
                                        .font(look::bold(15.0))
                                        .color(look::ink(dark)),
                                );
                                ui.label(egui::RichText::new(conn.peer.as_str()).size(12.5).color(look::muted(dark)));
                            });
                        });
                    }
                });
            }
            look::group_label(ui, "Another computer");
            look::card(ui, |ui| self.viewer.card_ui(ui));
            look::group_label(ui, "Remote access");
            look::card(ui, |ui| {
                let port = if self.running {
                    self.address
                        .as_deref()
                        .and_then(|a| a.rsplit_once(':'))
                        .and_then(|(_, p)| p.parse::<u16>().ok())
                } else {
                    None
                };
                self.remote.ui(ui, port);
            });
            // The suite rule for folds: an opened one scrolls fully on screen.
            if std::mem::take(&mut self.reveal_advanced) {
                ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
            }
        }
        ui.add_space(18.0);
    }

    /// Tune this app: the settings and the rarer things, in one window, as the
    /// web apps' Tune this app (James, 2026-12-21: "Move the security info into
    /// tune this app (new) and move advanced items into tune this app also").
    /// Folds open on a click.
    fn show_tune(&mut self, ctx: &egui::Context) {
        if !self.tune_open {
            return;
        }
        let mut open = true;
        egui::Window::new("🎛  Tune this app")
            .id(egui::Id::new("tune_this_app"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let max_h = ctx.screen_rect().height() - 140.0;
                egui::ScrollArea::vertical().max_height(max_h.max(200.0)).show(ui, |ui| {
                    ui.set_width(340.0);
                    self.tune_ui(ctx, ui);
                });
            });
        if !open {
            self.tune_open = false;
        }
    }

    fn tune_ui(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        look::group_label(ui, "Appearance");
        look::card(ui, |ui| {
            // Dark mode reflects the effective theme and pins it once toggled.
            let mut dark = self.dark_mode.unwrap_or(ui.visuals().dark_mode);
            if look::tick(ui, &mut dark, "Dark mode").changed() {
                self.dark_mode = Some(dark);
            }
            let follow = self.dark_mode.is_none();
            if look::radio(ui, follow, "Follow the system theme").clicked() {
                self.dark_mode = None;
            }
        });

        look::group_label(ui, "Language");
        look::card(ui, |ui| {
            let _ = look::radio(ui, true, "English");
            ui.label(egui::RichText::new("More coming soon").size(12.5).color(look::muted(ui.visuals().dark_mode)));
        });

        look::group_label(ui, "Connecting");
        look::card(ui, |ui| {
            let mut dont = !self.auto_connect;
            if look::tick(ui, &mut dont, "Don't connect automatically").changed() {
                self.auto_connect = !dont;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Port");
                ui.add(egui::TextEdit::singleline(&mut self.port).hint_text("auto").desired_width(64.0));
                if look::button(ui, "Apply", look::Rank::Quiet).clicked() {
                    self.start(ctx);
                }
            });
            ui.small("Blank = first free port.");
            ui.add_space(4.0);
            let has_recent = !self.recent.lock().unwrap().is_empty();
            if look::button_enabled(ui, has_recent, "Clear recent connections", look::Rank::Quiet).clicked() {
                self.recent.lock().unwrap().clear();
            }
        });

        // Security: an honest summary of what is and isn't protected, folded.
        look::group_label(ui, "Security");
        look::card(ui, |ui| {
            if look::disclosure(ui, "What's protected, and what isn't", self.tune_security_open).clicked() {
                self.tune_security_open = !self.tune_security_open;
            }
            if self.tune_security_open {
                ui.add_space(6.0);
                ui.label(egui::RichText::new("What's protected").strong());
                ui.label("• A 4-digit pairing PIN is required to connect; scanning the QR fills it in automatically.");
                ui.label("• The PIN changes every time the host starts, unless you choose your own in the Actions menu.");
                ui.label("• The host only accepts connections while it is running. Once a device has easy connect, closing this window keeps it running on the taskbar, unless you tick \"Quit when this window is closed\" under Paired devices.");
                // ⚠️ CORRECTED 2026-08-29. These two bullets said
                // "Traffic is sent unencrypted over your local network
                // (no TLS)" and "the PIN is a basic gate, not
                // encryption". That was written 2026-06-17 and stopped
                // being true on 2026-08-26, when the Noise tunnel
                // landed (crates/transport) and made the PIN the
                // pre-shared key. The copy understated the app rather
                // than overstating it, which is why nothing caught it —
                // but it flatly contradicted the new About panel two
                // items along in the same menu.
                ui.label("• The connection is encrypted end to end, with your PIN as the key, so nobody else on the network can read the screen or the keystrokes.");
                // Keep in step with extender_transport::guard.
                ui.label("• After three wrong PINs in a row the host stops accepting connections for a while (1 second, doubling each time, up to 5 minutes), so the PIN can't be guessed quickly.");
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Not fully locked down").strong());
                ui.label("• The PIN is what the encryption is built on, so anyone who has it (or sees the QR) can connect and control this PC.");
                ui.label("• An old client that predates the encryption can still connect in plaintext; the host logs a warning when one does.");
                ui.label("• A PIN you chose keeps working until you change it, for anyone who has learned it.");
                ui.label("• That pause is for everyone: while someone keeps guessing, your own devices have to wait too.");
                ui.label("• A device you allow easy connect can connect without the PIN whenever the host is running, so allow only your own, and untick it under Paired devices if it is lost.");
                ui.label("• The host listens on all network interfaces on its port.");
                ui.add_space(6.0);
                ui.small("Tip: regenerate the PIN (Actions menu) after showing your screen to others.");
            }
        });

        // Advanced: the knowledge base, then About this app, which stays last,
        // as in the web apps.
        //
        // ⚠️ APP_VERSION is passed IN. It is env!("CARGO_PKG_VERSION"), which
        // resolves against the crate being compiled — read inside host-ui it
        // would report host-ui's version, not this host's.
        look::group_label(ui, "Advanced");
        look::card(ui, |ui| {
            if look::button(ui, "📖  Knowledge base", look::Rank::Quiet).clicked() {
                self.knowledge.open();
                self.tune_open = false;
            }
            ui.add_space(4.0);
            if look::disclosure(ui, "About this app", self.tune_about_open).clicked() {
                self.tune_about_open = !self.tune_about_open;
            }
            if self.tune_about_open {
                ui.add_space(6.0);
                about_panel(ui, APP_VERSION);
            }
        });
        ui.add_space(8.0);
    }

    /// The Universal navbar row: product logo + "Geek Apps" switcher, an Actions
    /// menu (host controls), then a Profile menu (theme/language) and the UNI·SIM
    /// mark with a changelog popup. Mirrors the suite's web navbar layout.
    fn show_navbar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.logo.is_none() {
            if let Some(img) = crate::qr::logo_image(48) {
                self.logo =
                    Some(ctx.load_texture("unisim-logo", img, egui::TextureOptions::LINEAR));
            }
        }
        if self.app_logo.is_none() {
            if let Some(img) = crate::qr::app_icon_image(64) {
                self.app_logo =
                    Some(ctx.load_texture("app-logo", img, egui::TextureOptions::LINEAR));
            }
        }
        if self.avatar.is_none() {
            self.avatar = Some(ctx.load_texture(
                "profile-avatar",
                crate::qr::profile_avatar_image(48),
                egui::TextureOptions::LINEAR,
            ));
        }
        let logo = self.logo.as_ref().map(eframe::egui::TextureHandle::id);
        let app_logo = self.app_logo.as_ref().map(eframe::egui::TextureHandle::id);
        let avatar = self.avatar.as_ref().map(eframe::egui::TextureHandle::id);
        let dark = ui.visuals().dark_mode;
        style_navbar(ui, dark);

        egui::menu::bar(ui, |ui| {
            // Left: product mark + "Universal Screens" → the Geek Apps switcher.
            if let Some(id) = app_logo {
                ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                    id,
                    egui::vec2(24.0, 24.0),
                )));
            }
            let title = ui.menu_button(look::suite_title(dark), |ui| {
                ui.label(egui::RichText::new("Geeky").strong());
                ui.label(egui::RichText::new("UNI·SIM open-source").weak().small());
                ui.separator();
                let _ = ui.selectable_label(true, "Universal Screens (this app)");
                for (name, path, blurb) in SIBLING_APPS {
                    ui.hyperlink_to(
                        egui::RichText::new(*name).strong(),
                        format!("{OPENSOURCE_ROOT}/{path}"),
                    );
                    ui.label(egui::RichText::new(*blurb).weak().small());
                }
                ui.separator();
                ui.hyperlink_to("Browse the suite ↗", OPENSOURCE_URL);
            });
            look::suite_title_chevron(ui, title.response.rect, title.inner.is_some());

            sep_dot(ui, dark);

            // Actions: host controls (moved out of the old "More options").
            ui.menu_button("Actions", |ui| {
                if self.running {
                    // Restart re-reads the network (new Wi-Fi / IP) and rebinds in
                    // one click — start() stops first. (Closing the window stops it.)
                    if ui.button("🔄  Restart host").clicked() {
                        self.start(ctx);
                        ui.close_menu();
                    }
                } else if ui.button("▶  Start hosting").clicked() {
                    self.start(ctx);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("🔁  Regenerate PIN").clicked() {
                    self.pin = gen_pin();
                    // A regenerated PIN is a random one, so it stops being "your
                    // own" — otherwise the old one would come back next start.
                    self.own_pin = None;
                    if self.running {
                        self.start(ctx); // restart so the new PIN is enforced
                    }
                    ui.close_menu();
                }
                // Submenus open on a click, never on hover (James, 2026-12-21):
                // "Use my own PIN" opens in place, "Paired devices" opens its
                // window, and the rest lives in Tune this app.
                if ui.button(if self.own_pin_open { "🔑  Use my own PIN  ▾" } else { "🔑  Use my own PIN  ›" }).clicked() {
                    self.own_pin_open = !self.own_pin_open;
                }
                if self.own_pin_open {
                    ui.indent("own-pin", |ui| {
                        if let Some(change) = self.own_pin_editor.ui(ui, self.own_pin) {
                            self.apply_own_pin(change, ctx);
                            self.own_pin_open = false;
                            ui.close_menu();
                        }
                    });
                }
                if ui.button("🔗  Paired devices…").clicked() {
                    extender_host_ui::request_manage_paired();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("🎛  Tune this app…").clicked() {
                    self.tune_open = true;
                    ui.close_menu();
                }
            });

            // Right side: Profile (settings) and the UNI·SIM changelog mark.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // UNI·SIM mark → "what's new" popup.
                let mark = if let Some(id) = logo {
                    ui.add(
                        egui::ImageButton::new(egui::load::SizedTexture::new(
                            id,
                            egui::vec2(20.0, 20.0),
                        ))
                        .frame(false),
                    )
                } else {
                    ui.button("UNI·SIM")
                }
                .on_hover_text("What's new");
                let popup_id = ui.make_persistent_id("changelog_popup");
                if mark.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup::popup_below_widget(
                    ui,
                    popup_id,
                    &mark,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        ui.set_min_width(230.0);
                        ui.label(
                            egui::RichText::new(format!("Universal Screens v{APP_VERSION}")).strong(),
                        );
                        ui.separator();
                        for line in CHANGELOG {
                            ui.label(*line);
                        }
                        ui.separator();
                        // The list above is a build-time snapshot; this is the
                        // live feed the web apps' ChangelogMenu reads. Without
                        // it the menu silently goes stale between releases and
                        // nothing on screen admits that.
                        ui.hyperlink_to("See all changes ↗", CHANGELOG_URL);
                    },
                );

                sep_dot(ui, dark);

                sep_dot(ui, dark);
                // The trigger is the avatar disc rather than the word "Profile":
                // the suite's web chrome puts UserProfile behind a circular
                // avatar, and this bar is meant to read as that same navbar.
                // menu_custom_button, not menu_button, because the trigger is a
                // frameless image — menu_button would draw a button box round it.
                let profile_btn = match avatar {
                    Some(id) => egui::Button::image(egui::Image::from_texture(
                        egui::load::SizedTexture::new(id, egui::vec2(24.0, 24.0)),
                    ))
                    .frame(false),
                    // Only reachable if the texture upload failed. A word is a
                    // worse trigger than a disc but an infinitely better one
                    // than nothing at all, which is what an Image with no
                    // texture would render.
                    None => egui::Button::new("Profile").frame(false),
                };
                egui::menu::menu_custom_button(ui, profile_btn, |ui| {
                    // Optional, and identity-only on a host — see
                    // host-ui/account.rs for why there is nothing here to sync.
                    account_menu_row(ui, &mut self.account);
                    ui.separator();
                    // Theme, language, connecting, security and the rarer
                    // things: one window, as the web apps' Tune this app.
                    if ui.button("🎛  Tune this app…").clicked() {
                        self.tune_open = true;
                        ui.close_menu();
                    }
                })
                .response
                // The disc carries no text, so without this the control is
                // unnameable — nothing on hover, nothing for assistive tech.
                .on_hover_text("Profile & tuning");
            });
        });
    }
}

impl eframe::App for HostApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, VIEWER_KEY, &self.viewer.prefs());
        eframe::set_value(storage, "auto_connect", &self.auto_connect);
        eframe::set_value(storage, BACKGROUND_KEY, &self.background);
        eframe::set_value(storage, "dark_mode", &self.dark_mode);
        eframe::set_value(storage, OWN_PIN_KEY, &self.own_pin);
        eframe::set_value(storage, KB_LANGUAGE_KEY, &self.knowledge.language);
        eframe::set_value(storage, "port", &self.port);
        eframe::set_value(storage, "recent", &*self.recent.lock().unwrap());
    }

    // Don't restore egui's own memory (it would carry a stale theme over our
    // pastel visuals); we still persist our own values via `save`.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    // Stop the background LAN discovery threads on a clean exit (the beacon is
    // already stopped when serving stops; the listener runs for the whole app).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.listener_stop.store(true, Ordering::Relaxed);
        self.beacon_stop.store(true, Ordering::Relaxed);
        // Withdraw the DNS-SD advertisement so browsers drop us straight away
        // instead of waiting out the record TTL.
        if let Some(ad) = self.mdns_ad.take() {
            ad.shutdown();
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Follow the OS theme by default; honour the user's override if set.
        ctx.set_theme(match self.dark_mode {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        });

        // egui's own widgets in the phone's terms (text, fields, menus).
        look::apply_style(ctx);
        // Colour the title bar to match the app's bar (not the OS), when the theme changes.
        let dark = ctx.style().visuals.dark_mode;
        if let Some(hwnd) = window_hwnd(frame) {
            // For a click on the "Easy connect was used" toast to restore.
            crate::notify::set_window(hwnd);
            if self.caption_dark != Some(dark) {
                self.caption_dark = Some(dark);
                set_title_bar(hwnd, look::bar_surface(dark), dark);
            }
            // Re-assert the transparent caption (small) icon every frame: winit/
            // eframe re-applies the window icon (which feeds the taskbar) after our
            // first frame, which would otherwise restore the icon in the title bar.
            strip_title_chrome(hwnd);
        }

        // The UNI·SIM brand strip ("light bar") is painted on a foreground layer
        // across the very top (see paint_brand_strip) — no panel, so no seam line.
        // The sign-in window, when the profile menu's account row opened it.
        // Draws nothing otherwise, and drains its worker thread either way.
        show_account_window(ctx, &mut self.account);
        // Tune this app, from Actions or the profile menu.
        self.show_tune(ctx);
        // The knowledge base, when Tune this app opened it.
        show_knowledge_window(ctx, &mut self.knowledge);

        // Closing the window keeps the host running, minimised to the taskbar,
        // while a device has easy connect (and it is serving); otherwise it
        // quits as before.
        if ctx.input(|i| i.viewport().close_requested())
            && self.running
            && self.background.keep_running(easy_connect_in_use())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        // "Allow easy connect?" for a device that just paired with the code.
        if show_easy_connect_question(ctx, "from anywhere on your network, even when this window is closed").is_some() {
            self.sync_sign_in();
        }
        // "Easy connect was used", and the Paired devices window it (or a
        // click on the toast, see notify.rs) opens.
        let background = &mut self.background;
        if extender_host_ui::show_easy_connect_notice(ctx, &mut self.paired_panel, |ui, easy| {
            background.ui(ui, easy, "on the taskbar")
        }) {
            self.sync_sign_in();
        }

        paint_brand_strip(ctx);

        // The Universal navbar — mirrors the @unisim/sdk web navbar so this host
        // and the opensource.unisim.co.uk/screens page feel like one product:
        // white bar, ~56px tall, with a slate bottom border.
        let border = look::bar_border(dark);
        egui::TopBottomPanel::top("navbar")
            .exact_height(56.0)
            .frame(
                egui::Frame::none()
                    .fill(look::bar_surface(dark))
                    .inner_margin(egui::Margin { left: 16.0, right: 12.0, top: 6.0, bottom: 6.0 })
                    .stroke(egui::Stroke::NONE),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.show_navbar(ctx, ui);
                // A 1px slate bottom border spanning the full width, like the web bar.
                let y = ui.max_rect().bottom() + 6.0;
                let screen = ctx.screen_rect();
                ui.painter().hline(screen.x_range(), y, egui::Stroke::new(1.0_f32, border));
            });

        // The grouped grey page the cards sit on, as the phone's.
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(look::page(dark)))
            .show(ctx, |ui| {
                look::page_scroll(ui, 20.0, |ui| {
                    self.show_connect(ctx, ui);
                });
            });

        // Draw the enlarged-QR overlay last so it sits above the whole window.
        self.show_qr_overlay(ctx);
    }
}





/// The Win32 `HWND` behind the eframe window, if available.
fn window_hwnd(frame: &eframe::Frame) -> Option<HWND> {
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut core::ffi::c_void)),
        _ => None,
    }
}

/// Recolour the window's title bar (DWM) to match the app theme: caption fill =
/// the app background, with the light/dark variant for the system buttons/text.
/// Best-effort (Windows 11); ignored on older Windows.
fn set_title_bar(hwnd: HWND, bg: egui::Color32, dark: bool) {
    let immersive: i32 = i32::from(dark);
    let caption = COLORREF(
        u32::from(bg.r()) | (u32::from(bg.g()) << 8) | (u32::from(bg.b()) << 16),
    );
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            std::ptr::addr_of!(immersive).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            std::ptr::addr_of!(caption).cast(),
            std::mem::size_of::<COLORREF>() as u32,
        );
        // Paint the caption *text* the same colour as the caption fill, so the
        // window title is invisible in the header but still set (the taskbar
        // button / hover shows the name).
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            std::ptr::addr_of!(caption).cast(),
            std::mem::size_of::<COLORREF>() as u32,
        );
    }
}

/// Blank the *caption* (small) icon while leaving the big icon — which the
/// taskbar and Alt-Tab use — as the UNI·SIM logo set via `with_icon`. On Windows
/// 11's DWM caption, clearing the icon to null reveals the system's generic icon,
/// so we set an explicit 1×1 fully-transparent icon (created once) for ICON_SMALL.
/// Best-effort; quietly ignored if creation fails.
fn strip_title_chrome(hwnd: HWND) {
    static TRANSPARENT_ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let icon = *TRANSPARENT_ICON.get_or_init(|| unsafe {
        // Monochrome 1×1: AND mask = 1 (transparent), XOR = 0. Rows are
        // DWORD-aligned, so one byte of data padded to 4.
        let and_mask = [0xFFu8; 4];
        let xor_mask = [0x00u8; 4];
        CreateIcon(None, 1, 1, 1, 1, and_mask.as_ptr(), xor_mask.as_ptr())
            .map(|h| h.0 as usize)
            .unwrap_or(0)
    });
    unsafe {
        // ICON_SMALL (0) → transparent; ICON_BIG keeps the taskbar logo.
        let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(0)), Some(LPARAM(icon as isize)));
    }
}



/// This machine's name (`COMPUTERNAME`), or a fallback.
fn host_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this PC".to_owned())
}




/// The best LAN address for a phone to reach: prefer a DHCP-assigned private IPv4
/// (a real Wi-Fi/Ethernet adapter), which sidesteps VPN tunnels, WSL/Hyper-V
/// virtual adapters and APIPA link-local addresses. Falls back to the default-
/// route address. This matters when a VPN (e.g. ProtonVPN) owns the default
/// route: the route-based pick would otherwise hand out the unreachable VPN IP.
fn best_lan_ip() -> Option<String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let ps = "(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | \
        Where-Object { $_.PrefixOrigin -eq 'Dhcp' -and $_.IPAddress -notlike '169.254.*' } | \
        Select-Object -ExpandProperty IPAddress -First 1)";
    if let Ok(out) = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-Command", ps])
        .output()
    {
        let ip = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if ip.parse::<std::net::Ipv4Addr>().is_ok() {
            return Some(ip);
        }
    }
    primary_lan_ip()
}

/// The IP of the default-route interface (no packets are sent). `None` if down.
fn primary_lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

// ---- device icons (drawn with the egui painter — no asset/brand-logo deps) ----



/// Render the connection QR at `size`, clickable to pop it up full-window for
/// easier scanning (the phone can be held further back). Returns whether it was
/// clicked this frame. A free function (not a method) so it can be called while
/// `self.wifi` is borrowed in `show_connect`.
fn qr_clickable(ui: &mut egui::Ui, tex: egui::TextureId, size: f32) -> bool {
    ui.add(
        egui::Image::from_texture(egui::load::SizedTexture::new(tex, egui::vec2(size, size)))
            .rounding(14.0),
    )
    .interact(egui::Sense::click())
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .on_hover_text("Click to enlarge for scanning")
    .clicked()
}



