//! The host control window (GUI mode). Mirrors the Windows host's layout and
//! UX so both platforms feel like one product: brand strip, Universal navbar,
//! two-step wizard (get the app → scan to connect), recent connections.
//!
//! macOS-specific changes vs. the Windows host:
//!   - No DWM title-bar recolouring (macOS uses standard window chrome).
//!   - No firewall management (macOS prompts automatically on first listen).
//!   - Wi-Fi password not extracted (keychain dialog deferred to a later version).

use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use std::time::{Duration, Instant};

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::background;
use crate::{serve_loop, HostEvent};
use extender_host_ui::{easy_connect_in_use, show_easy_connect_question, BackgroundPrefs, BACKGROUND_KEY};
use extender_host_ui::look::{self, Icon, Rank};

// The window chrome and helpers this host shares with the Windows one. See that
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

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");


#[derive(Clone, Serialize, Deserialize)]
struct RecentConn {
    platform: String,
    peer: String,
    /// Optional friendly name the user gave this saved connection. Shown as the
    /// main label (with the device/IP underneath) when set. `#[serde(default)]`
    /// keeps recents saved before this field existed loadable.
    #[serde(default)]
    name: Option<String>,
}

struct HostApp {
    /// Signing in is optional and identity-only on a host: there is no saved
    /// list here to follow an account (see host-ui/account.rs).
    account: UserAccount,
    auto_connect: bool,
    dark_mode: Option<bool>,
    /// The PIN being enforced right now (your own, or this start's random one).
    pin: u32,
    /// "Use my own PIN": kept across restarts when set; `None` (the default)
    /// means a fresh PIN every start. See host-ui's `OwnPinEditor`.
    own_pin: Option<u32>,
    own_pin_editor: OwnPinEditor,
    /// "Paired devices": who reconnects without the PIN, and Forget. See
    /// host-ui's `pairing` module.
    paired_panel: extender_host_ui::PairedDevicesPanel,
    /// Keep running in the Dock with the window closed, and start at sign-in,
    /// while a device has easy connect (host-ui's `background`).
    background: BackgroundPrefs,
    /// When the window was last hidden to the Dock (None = showing). The Dock
    /// click that brings it back is noticed in `update`.
    hidden_since: Option<Instant>,
    /// Actions ▸ Advanced ▸ Knowledge base. The articles are the shared ones in
    /// `apps/web/knowledge/`, embedded by host-ui.
    knowledge: KnowledgeReader,
    show_pc_info: bool,
    port: String,
    running: bool,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    recent: Arc<Mutex<Vec<RecentConn>>>,
    address: Option<String>,
    logo: Option<egui::TextureHandle>,
    app_logo: Option<egui::TextureHandle>,
    /// The big app icon at the top of the home screen.
    hero_logo: Option<egui::TextureHandle>,
    /// The "Advanced ›" fold on the home screen.
    show_advanced: bool,
    /// Scroll the Advanced fold on screen on the frame after it opens.
    reveal_advanced: bool,
    /// The signed-out profile disc — painted once, then cached like the logos.
    avatar: Option<egui::TextureHandle>,
    wifi: Option<crate::wifi::WifiInfo>,
    combined_qr: Option<egui::TextureHandle>,
    wifi_show_password: bool,
    show_pin: bool,
    /// LAN peers discovered via UDP multicast beacon.
    discovered_peers: Arc<Mutex<Vec<crate::discovery::DiscoveredPeer>>>,
    /// Stop flag for the always-on listener thread (set only when the app exits).
    listener_stop: Arc<AtomicBool>,
    /// Our own LAN IP, shared with the listener so it can filter out our beacon.
    own_ip: Arc<Mutex<Option<String>>>,
    /// Stop flag for the beacon sender (set in stop(), started fresh in start()).
    beacon_stop: Arc<AtomicBool>,
    /// DNS-SD advertisement (`_usscreens._tcp`) so phones can browse for this
    /// host — registered while serving, withdrawn in stop()/on_exit().
    mdns_ad: Option<crate::discovery::MdnsAd>,
    /// Virtual displays created for second-screen sessions — listed in the GUI so
    /// the user can rename / remove them. Shared with the serve loop.
    vdisplays: Arc<Mutex<crate::host::VDisplays>>,
    /// Who is connected right now, each with a Disconnect button.
    sessions: extender_host_ui::Sessions,
    /// In-progress friendly-name edit in the Virtual displays panel.
    rename_draft: String,
    /// The display id whose inline rename editor is open (None = closed). The
    /// editor isn't shown by default — it opens when "Rename" is clicked.
    renaming_id: Option<u32>,
    /// The recent-connection peer (IP) whose inline rename editor is open.
    renaming_peer: Option<String>,
    /// "Remote access": the shared panel (host-ui `remote`), which mints a code,
    /// dials the rendezvous and drops the code when the session ends.
    remote: extender_host_ui::RemoteAccessPanel,
    /// "Show another computer here": runs the bundled desktop client to watch
    /// another host (host-ui `viewer`). Clicking a Nearby computer fills it in.
    viewer: extender_host_ui::ViewerPanel,
    /// The connection QR the user tapped to enlarge for easier scanning (None =
    /// not enlarged). `qr_zoom_armed` guards against the very click that opened
    /// the overlay also closing it on the same frame.
    qr_zoom: Option<egui::TextureId>,
    qr_zoom_armed: bool,
}

impl HostApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
            paired_panel: extender_host_ui::PairedDevicesPanel::default(),
            background: storage.and_then(|s| eframe::get_value(s, BACKGROUND_KEY)).unwrap_or_default(),
            hidden_since: None,
            knowledge: KnowledgeReader::with_language(
                storage.and_then(|s| eframe::get_value::<String>(s, KB_LANGUAGE_KEY)),
            ),
            show_pc_info: false,
            account,
            auto_connect: storage
                .and_then(|s| eframe::get_value(s, "auto_connect"))
                .unwrap_or(true),
            // Light until the person picks otherwise, as the phone apps open
            // (the suite rule). A saved choice, "follow the system" included, is kept.
            dark_mode: storage
                .and_then(|s| eframe::get_value::<Option<bool>>(s, "dark_mode"))
                .unwrap_or(Some(false)),
            port: storage.and_then(|s| eframe::get_value(s, "port")).unwrap_or_default(),
            running: false,
            stop: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new("Not started".to_owned())),
            recent: Arc::new(Mutex::new(recent)),
            address: None,
            logo: None,
            app_logo: None,
            hero_logo: None,
            show_advanced: false,
            reveal_advanced: false,
            avatar: None,
            wifi: crate::wifi::current_wifi(),
            combined_qr: None,
            wifi_show_password: false,
            show_pin: false,
            discovered_peers,
            listener_stop,
            own_ip,
            beacon_stop: Arc::new(AtomicBool::new(true)), // starts in stopped state
            mdns_ad: None,
            vdisplays: Arc::new(Mutex::new(crate::host::VDisplays::default())),
            sessions: extender_host_ui::Sessions::new(),
            rename_draft: String::new(),
            renaming_id: None,
            renaming_peer: None,
            remote: extender_host_ui::RemoteAccessPanel::default(),
            viewer: {
                // Size, scaling, side and keep-awake are kept between launches.
                let mut viewer = extender_host_ui::ViewerPanel::default();
                if let Some(prefs) = storage.and_then(|s| eframe::get_value(s, VIEWER_KEY)) {
                    viewer.set_prefs(prefs);
                }
                viewer
            },
            qr_zoom: None,
            qr_zoom_armed: false,
        }
    }

    /// Render the connection QR at `size`, clickable to pop it up full-window for
    /// easier scanning (the phone can be held further back). TextureId is `Copy`,
    /// so callers pass the id and avoid borrowing `self.combined_qr` across this
    /// `&mut self` call.
    fn qr_image(&mut self, ui: &mut egui::Ui, tex: egui::TextureId, size: f32) {
        let resp = ui
            .add(
                egui::Image::from_texture(egui::load::SizedTexture::new(
                    tex,
                    egui::vec2(size, size),
                ))
                .rounding(14.0),
            )
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Click to enlarge for scanning");
        if resp.clicked() {
            self.qr_zoom = Some(tex);
            self.qr_zoom_armed = false;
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
    /// not been switched off. Called at start and after every change. Only an
    /// installed app touches the login item: a `cargo run` build would point it
    /// at a binary in `target/`.
    fn sync_sign_in(&self) {
        if !background::is_bundled() {
            return;
        }
        let wanted = self.background.start_at_sign_in(easy_connect_in_use());
        if let Err(e) = background::set_start_at_sign_in(wanted) {
            eprintln!("could not change starting at sign-in ({e})");
        }
    }

    /// Hide the window and the app to the Dock, still serving.
    fn hide_to_dock(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        background::App::hide();
        self.hidden_since = Some(Instant::now());
    }

    /// While hidden: bring the window back once the app is unhidden (a Dock
    /// click, opening it again, Cmd-Tab), and otherwise check twice a second.
    /// The grace period lets the hide itself land first.
    fn watch_dock(&mut self, ctx: &egui::Context) {
        let Some(since) = self.hidden_since else { return };
        if since.elapsed() > Duration::from_millis(600) && !background::App::is_hidden() {
            self.hidden_since = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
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
                        *self.status.lock().unwrap() =
                            format!("Could not use port {p}: {e}");
                        None
                    }
                },
                Err(_) => {
                    *self.status.lock().unwrap() = "Invalid port".to_owned();
                    None
                }
            },
        };
        let Some((listener, port)) = bound else { return };

        self.stop = Arc::new(AtomicBool::new(false));
        *self.status.lock().unwrap() = "Waiting for your phone…".to_owned();
        let stop = self.stop.clone();
        let status = self.status.clone();
        let recent = self.recent.clone();
        let ctx = ctx.clone();
        let pin = self.pin;
        let vdisplays = self.vdisplays.clone();
        let sessions = self.sessions.clone();
        thread::spawn(move || {
            serve_loop(&listener, &stop, pin, &vdisplays, &sessions, &|event| {
                match event {
                    HostEvent::Waiting => {
                        *status.lock().unwrap() = "Waiting for your phone…".to_owned();
                    }
                    HostEvent::Connected { peer, platform } => {
                        let ip =
                            peer.rsplit_once(':').map_or(peer.clone(), |(a, _)| a.to_owned());
                        let mut list = recent.lock().unwrap();
                        // Preserve any friendly name the user gave this peer when it
                        // reconnects (we re-insert it at the top).
                        let prior_name = list.iter().find(|c| c.peer == ip).and_then(|c| c.name.clone());
                        list.retain(|c| c.peer != ip);
                        list.insert(
                            0,
                            RecentConn {
                                platform: platform_tag(platform).to_owned(),
                                peer: ip,
                                name: prior_name,
                            },
                        );
                        list.truncate(RECENT_MAX);
                        *status.lock().unwrap() = format!("Connected: {peer}");
                    }
                    HostEvent::Disconnected(peer) => {
                        *status.lock().unwrap() =
                            format!("{peer} disconnected — waiting…");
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
        self.wifi = crate::wifi::current_wifi();
        self.combined_qr = None;
        self.running = true;

        // Tell the listener our own IP so it can ignore our own beacons.
        *self.own_ip.lock().unwrap() = Some(ip.clone());
        // Stop the previous beacon (if any) and start a fresh one.
        self.beacon_stop.store(true, Ordering::Relaxed);
        let beacon_stop = Arc::new(AtomicBool::new(false));
        self.beacon_stop = beacon_stop.clone();
        crate::discovery::start_beacon(crate::host_name(), port, beacon_stop);
        // And advertise over DNS-SD so the phone apps' host browsers (Android
        // NSD / iOS Bonjour) list this Mac under their own "Nearby".
        self.mdns_ad = crate::discovery::advertise_mdns(&crate::host_name(), port).ok();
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

    /// The home screen, laid out like the phone apps' (2026-12-17, James: "make
    /// the mac app a lot more coherent with the iphone app"): a grouped grey
    /// page, the app icon and name as the hero, white rounded cards, small grey
    /// capitals over each group, and the rarer things folded under "Advanced ›".
    /// The look lives in host-ui's `look`, shared with the Windows and Linux hosts.
    fn show_connect(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;

        // Hero: the app icon (click: this Mac's name), the name, what to do.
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
                    .on_hover_text("Click to show this Mac's name");
                if resp.clicked() {
                    self.show_pc_info = !self.show_pc_info;
                }
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Universal Screens").font(look::bold(28.0)));
            if self.show_pc_info {
                ui.label(egui::RichText::new(format!("This Mac: {}", crate::host_name())).color(look::muted(dark)));
            }
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Scan with your phone to connect")
                    .size(15.0)
                    .color(look::muted(dark)),
            );
        });
        ui.add_space(14.0);

        // The code, in its own card.
        look::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                if self.running && self.address.is_some() {
                    if self.combined_qr.is_none() {
                        if let Some(addr) = &self.address {
                            let url = connect_url(addr, self.pin, self.wifi.as_ref().map(crate::wifi::as_qr));
                            if let Some(image) = crate::qr::branded_qr_app(&url) {
                                self.combined_qr =
                                    Some(ctx.load_texture("combined_qr", image, egui::TextureOptions::LINEAR));
                            }
                        }
                    }
                    if let Some(id) = self.combined_qr.as_ref().map(egui::TextureHandle::id) {
                        self.qr_image(ui, id, 200.0);
                    }
                } else if !self.running {
                    ui.add_space(6.0);
                    if look::prominent_button(ui, "▶  Start hosting").clicked() {
                        self.start(ctx);
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(self.status.lock().unwrap().clone())
                            .small()
                            .color(look::muted(dark)),
                    );
                }
                ui.add_space(8.0);
                // What the scan is FOR: a stranger opening this window otherwise
                // sees a code and no reason to scan it (2026-10-05).
                ui.label(
                    egui::RichText::new(
                        "Your phone becomes a clicker, trackpad, remote control or second screen for this Mac. \
                         No app yet? Scan with the phone's camera and it takes you there.",
                    )
                    .color(look::muted(dark)),
                );
            });
        });

        if let Some(wifi) = &self.wifi {
            look::group_label(ui, "Network");
            look::card(ui, |ui| {
                ui.label(egui::RichText::new(&wifi.ssid).strong());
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
        // app lists them. Click one to show it here.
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
                    let pin_text = if self.show_pin { format!("PIN {:04}", self.pin) } else { "PIN ••••".to_owned() };
                    let hint = if self.show_pin { "Click to hide" } else { "Click to reveal" };
                    let resp = ui
                        .add(egui::Label::new(egui::RichText::new(pin_text).size(18.0).color(look::muted(dark))).sense(egui::Sense::click()))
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

        // Second-screen displays, while there are any.
        if !self.vdisplays.lock().unwrap().entries.is_empty() {
            self.show_virtual_displays(ui);
        }

        // "Advanced ›": the things most people never need, folded away, as on
        // the phone.
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if look::disclosure(ui, "Advanced", self.show_advanced).clicked() {
                self.show_advanced = !self.show_advanced;
                self.reveal_advanced = self.show_advanced;
            }
        });
        if self.show_advanced {
            self.show_recent(ui, dark);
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
            if self.vdisplays.lock().unwrap().entries.is_empty() {
                self.show_virtual_displays(ui);
            }
            // The suite rule for folds: an opened one scrolls fully on screen.
            if std::mem::take(&mut self.reveal_advanced) {
                ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
            }
        }
        ui.add_space(18.0);
    }

    /// Recent connections, with Rename, in the Advanced fold.
    fn show_recent(&mut self, ui: &mut egui::Ui, dark: bool) {
        let recent = self.recent.lock().unwrap().clone();
        if recent.is_empty() {
            return;
        }
        look::group_label(ui, "Recent connections");
        let mut rename_peer: Option<(String, String)> = None; // (peer, new name)
        look::card(ui, |ui| {
            for conn in recent.iter().take(3) {
                // The friendly name (with the device in brackets) when set, else
                // the device type; the address underneath.
                let label = match &conn.name {
                    Some(n) if !n.trim().is_empty() => format!("{} ({})", n.trim(), platform_display(&conn.platform)),
                    _ => platform_display(&conn.platform).to_string(),
                };
                ui.horizontal(|ui| {
                    device_icon(ui, DeviceKind::from_tag(&conn.platform), 18.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(label.as_str()).font(look::bold(15.0)).color(look::ink(dark)));
                        ui.label(egui::RichText::new(conn.peer.as_str()).size(12.5).color(look::muted(dark)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if look::chip(ui, "Rename").clicked() {
                            if self.renaming_peer.as_deref() == Some(conn.peer.as_str()) {
                                self.renaming_peer = None;
                            } else {
                                self.renaming_peer = Some(conn.peer.clone());
                                self.renaming_id = None; // close any display editor
                                self.rename_draft = conn.name.clone().unwrap_or_default();
                            }
                        }
                    });
                });
                if self.renaming_peer.as_deref() == Some(conn.peer.as_str()) {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.rename_draft).desired_width(160.0).margin(egui::vec2(8.0, 6.0)));
                        if look::button(ui, "Apply", Rank::Primary).clicked() {
                            rename_peer = Some((conn.peer.clone(), self.rename_draft.clone()));
                        }
                        if look::button(ui, "Cancel", Rank::Quiet).clicked() {
                            self.renaming_peer = None;
                        }
                    });
                    ui.small("Leave blank to reset to the device name.");
                }
            }
        });
        if let Some((peer, new_name)) = rename_peer {
            let trimmed = new_name.trim();
            let mut list = self.recent.lock().unwrap();
            if let Some(c) = list.iter_mut().find(|c| c.peer == peer) {
                c.name = if trimmed.is_empty() { None } else { Some(trimmed.to_owned()) };
            }
            self.renaming_peer = None;
        }
    }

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
            if let Some(id) = app_logo {
                ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                    id,
                    egui::vec2(24.0, 24.0),
                )));
            }
            let title = ui.menu_button(
                look::suite_title(dark),
                |ui| {
                    ui.label(egui::RichText::new("Geeky").strong());
                    ui.label(egui::RichText::new("UNI·SIM open-source").weak().small());
                    ui.separator();
                    let _ = ui.selectable_label(true, "Universal Screens — this app");
                    for (name, path, blurb) in SIBLING_APPS {
                        ui.hyperlink_to(
                            egui::RichText::new(*name).strong(),
                            format!("{OPENSOURCE_ROOT}/{path}"),
                        );
                        ui.label(egui::RichText::new(*blurb).weak().small());
                    }
                    ui.separator();
                    ui.hyperlink_to("Browse the suite ↗", OPENSOURCE_URL);
                },
            );
            look::suite_title_chevron(ui, title.response.rect, title.inner.is_some());

            sep_dot(ui, dark);

            ui.menu_button("Actions", |ui| {
                if self.running {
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
                        self.start(ctx);
                    }
                    ui.close_menu();
                }
                ui.menu_button("🔑  Use my own PIN", |ui| {
                    if let Some(change) = self.own_pin_editor.ui(ui, self.own_pin) {
                        self.apply_own_pin(change, ctx);
                        ui.close_menu();
                    }
                });
                ui.menu_button("🔗  Paired devices", |ui| {
                    let mut changed = self.paired_panel.ui(ui);
                    let easy = self.paired_panel.any_easy_connect();
                    changed |= self.background.ui(ui, easy, "in the Dock");
                    if changed {
                        self.sync_sign_in();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Port");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.port)
                            .hint_text("auto")
                            .desired_width(56.0),
                    );
                    if ui.button("Apply").clicked() {
                        self.start(ctx);
                    }
                });
                ui.small("Blank = first free port.");
                ui.separator();
                let has_recent = !self.recent.lock().unwrap().is_empty();
                if ui
                    .add_enabled(has_recent, egui::Button::new("🗑  Clear recent connections"))
                    .clicked()
                {
                    self.recent.lock().unwrap().clear();
                    ui.close_menu();
                }
                ui.separator();
                // Advanced — the same category the web apps gained on
                // 2026-08-29, in the same place in the same menu, holding the
                // same "About this app". The panel itself is shared (host-ui),
                // so the two hosts cannot drift apart on what the app claims.
                //
                // ⚠️ APP_VERSION is passed IN. It is env!("CARGO_PKG_VERSION"),
                // which resolves against the crate being compiled — read inside
                // host-ui it would report host-ui's version, not this host's.
                ui.menu_button("⚙  Advanced", |ui| {
                    // The knowledge base sits above About, which stays last,
                    // as in the web apps' Advanced menu.
                    if ui.button("📖  Knowledge base").clicked() {
                        self.knowledge.open();
                        ui.close_menu();
                    }
                    ui.menu_button("ℹ  About this app", |ui| {
                        about_panel(ui, APP_VERSION);
                    });
                });
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                            egui::RichText::new(format!("Universal Screens v{APP_VERSION}"))
                                .strong(),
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
                    let mut dark = self.dark_mode.unwrap_or(ui.visuals().dark_mode);
                    if ui.checkbox(&mut dark, "🌙  Dark mode").changed() {
                        self.dark_mode = Some(dark);
                    }
                    if ui.button("Follow system theme").clicked() {
                        self.dark_mode = None;
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("🌐  Language", |ui| {
                        let _ = ui.selectable_label(true, "English");
                        ui.add_enabled(false, egui::Button::new("More coming soon"));
                    });
                    ui.separator();
                    let mut dont = !self.auto_connect;
                    if ui.checkbox(&mut dont, "Don't connect automatically").changed() {
                        self.auto_connect = !dont;
                    }
                    ui.separator();
                    // Optional, and identity-only on a host — see
                    // host-ui/account.rs for why there is nothing here to sync.
                    account_menu_row(ui, &mut self.account);
                })
                .response
                // The disc carries no text, so without this the control is
                // unnameable — nothing on hover, nothing for assistive tech.
                .on_hover_text("Profile & tuning");
            });
        });
    }

    /// Lists the virtual displays created for second-screen sessions, and lets the
    /// user give them a friendly name (overriding the per-device label) or remove
    /// them — straight from the Mac, as the backlog asked.
    fn show_virtual_displays(&mut self, ui: &mut egui::Ui) {
        // Snapshot under the lock so the UI never holds it while drawing.
        let (entries, friendly): (Vec<(u32, String, String, (u32, u32))>, Option<String>) = {
            let s = self.vdisplays.lock().unwrap();
            (
                s.entries
                    .iter()
                    .map(|d| (d.id, d.name.clone(), d.device_base.clone(), d.size))
                    .collect(),
                s.friendly_name.clone(),
            )
        };

        let dark = ui.visuals().dark_mode;
        look::group_label(ui, &format!("Virtual displays ({})", entries.len()));
        look::card(ui, |ui| {
            let mut remove_id: Option<u32> = None;
            let mut apply_name = false;
            let mut place: Option<(u32, String, extender_protocol::DisplaySide)> = None;

            if entries.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "None yet. Connect a phone in Second-screen mode to create one.",
                    )
                    .weak(),
                );
            }
            for (id, actual_name, device_base, (w, h)) in &entries {
                // The row's main name reflects the friendly override live, e.g.
                // "Screen (iPhone)". The actual macOS display name catches up on
                // the next reconnect (a CGVirtualDisplay can't be renamed live).
                let label = crate::host::resolved_name(friendly.as_deref(), device_base);
                let pending = label != *actual_name;
                ui.horizontal(|ui| {
                    let (tile, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                    Icon::Display.paint(ui.painter(), tile.shrink(6.0), look::accent_text(dark));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(label.as_str()).font(look::bold(15.0)).color(look::ink(dark)));
                        ui.label(egui::RichText::new(format!("{w}×{h} · id {id}")).size(12.5).color(look::muted(dark)));
                    });
                });
                look::chip_row(ui, |ui| {
                    // Rename opens an inline editor (closed by default); a second
                    // click closes it again.
                    if look::chip(ui, "Rename").clicked() {
                        if self.renaming_id == Some(*id) {
                            self.renaming_id = None;
                        } else {
                            self.renaming_id = Some(*id);
                            // Pre-fill with the friendly part only, so re-renaming
                            // never nests the "(device)" brackets.
                            self.rename_draft = friendly.clone().unwrap_or_default();
                        }
                    }
                    if look::danger_chip(ui, "Remove").clicked() {
                        remove_id = Some(*id);
                        if self.renaming_id == Some(*id) {
                            self.renaming_id = None;
                        }
                    }
                });

                // Where it sits relative to this Mac's main display, so nobody has
                // to drag it into place in System Settings → Displays. Remembered
                // for the device and reapplied whenever its display is created.
                let current = crate::placement::saved(device_base);
                ui.label(egui::RichText::new("Sits").size(12.5).color(look::muted(dark)));
                look::chip_row(ui, |ui| {
                    for (side, text) in [
                        (extender_protocol::DisplaySide::Left, "◀ Left"),
                        (extender_protocol::DisplaySide::Right, "Right ▶"),
                        (extender_protocol::DisplaySide::Above, "▲ Above"),
                        (extender_protocol::DisplaySide::Below, "▼ Below"),
                    ] {
                        if look::pick_chip(ui, text, current == Some(side))
                            .on_hover_text(format!("Put this screen {} of the Mac's main screen", match side {
                                extender_protocol::DisplaySide::Left => "to the left",
                                extender_protocol::DisplaySide::Right => "to the right",
                                extender_protocol::DisplaySide::Above => "above",
                                extender_protocol::DisplaySide::Below => "below",
                            }))
                            .clicked()
                        {
                            place = Some((*id, device_base.clone(), side));
                        }
                    }
                });

                // Inline rename editor for this display — only when opened.
                if self.renaming_id == Some(*id) {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.rename_draft).desired_width(160.0).margin(egui::vec2(8.0, 6.0)));
                        if look::button(ui, "Apply", Rank::Primary).clicked() {
                            apply_name = true;
                        }
                        if look::button(ui, "Cancel", Rank::Quiet).clicked() {
                            self.renaming_id = None;
                        }
                    });
                    ui.small("Leave blank to reset to the device name.");
                } else if pending {
                    ui.small(
                        egui::RichText::new("Reconnect the phone to apply the new name.").weak(),
                    );
                }
            }

            if let Some((id, device, side)) = place {
                crate::host::place_display(id, &device, side);
            }
            if let Some(id) = remove_id {
                crate::host::remove_display(&self.vdisplays, id);
            }
            if apply_name {
                crate::host::set_friendly_name(&self.vdisplays, Some(self.rename_draft.clone()));
                self.renaming_id = None;
            }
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

    fn persist_egui_memory(&self) -> bool {
        false
    }

    // Stop the background discovery threads and withdraw the DNS-SD
    // advertisement on a clean exit, so browsers drop us straight away instead
    // of waiting out the record TTL. (Mirrors the Windows host.)
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.listener_stop.store(true, Ordering::Relaxed);
        self.beacon_stop.store(true, Ordering::Relaxed);
        if let Some(ad) = self.mdns_ad.take() {
            ad.shutdown();
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_theme(match self.dark_mode {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        });

        // Closing the window keeps the host running in the Dock while a device
        // has easy connect (and it is serving); otherwise it quits as before.
        if ctx.input(|i| i.viewport().close_requested())
            && self.running
            && self.background.keep_running(easy_connect_in_use())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_dock(ctx);
        }
        self.watch_dock(ctx);

        // The sign-in window, when the profile menu's account row opened it.
        // Draws nothing otherwise, and drains its worker thread either way.
        show_account_window(ctx, &mut self.account);
        // The knowledge base, when Actions ▸ Advanced opened it.
        show_knowledge_window(ctx, &mut self.knowledge);
        // "Allow easy connect?" for a device that just paired with the code.
        if show_easy_connect_question(ctx, "from anywhere on your network, even when this window is closed").is_some() {
            self.sync_sign_in();
        }
        // "Easy connect was used", and the Paired devices window it (or a click
        // on the system notification) opens.
        let background = &mut self.background;
        if extender_host_ui::show_easy_connect_notice(ctx, &mut self.paired_panel, |ui, easy| {
            background.ui(ui, easy, "in the Dock")
        }) {
            self.sync_sign_in();
        }

        paint_brand_strip(ctx);

        let dark = ctx.style().visuals.dark_mode;
        // egui's own widgets in the phone's terms (text, fields, menus).
        look::apply_style(ctx);
        let border = look::bar_border(dark);
        egui::TopBottomPanel::top("navbar")
            .exact_height(56.0)
            .frame(
                egui::Frame::none()
                    .fill(look::bar_surface(dark))
                    .inner_margin(egui::Margin {
                        left: 16.0,
                        right: 12.0,
                        top: 6.0,
                        bottom: 6.0,
                    })
                    .stroke(egui::Stroke::NONE),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.show_navbar(ctx, ui);
                let y = ui.max_rect().bottom() + 6.0;
                let screen = ctx.screen_rect();
                ui.painter().hline(screen.x_range(), y, egui::Stroke::new(1.0_f32, border));
            });

        // Footer: "With ❤ from UNISIM.co.uk" + security info button.
        egui::TopBottomPanel::bottom("footer")
            .exact_height(36.0)
            .frame(
                egui::Frame::none()
                    .fill(look::bar_surface(dark))
                    .inner_margin(egui::Margin { left: 16.0, right: 12.0, top: 6.0, bottom: 6.0 })
                    .stroke(egui::Stroke::NONE),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let y = ui.max_rect().top() - 6.0;
                let screen = ctx.screen_rect();
                ui.painter().hline(screen.x_range(), y, egui::Stroke::new(1.0_f32, border));

                let muted = if dark {
                    egui::Color32::from_rgb(0x9a, 0x9a, 0xa6)
                } else {
                    egui::Color32::from_rgb(0x6b, 0x6b, 0x76)
                };
                ui.horizontal(|ui| {
                    let btn_w = 28.0;
                    ui.add_space(btn_w);
                    let remaining = ui.available_width() - btn_w;
                    ui.allocate_ui(egui::vec2(remaining, ui.available_height()), |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.hyperlink_to(
                                egui::RichText::new("With \u{2764} from UNISIM.co.uk")
                                    .color(muted)
                                    .size(12.0),
                                "https://opensource.unisim.co.uk",
                            );
                        });
                    });
                    let lock = ui.button("\u{1f512}").on_hover_text("Security");
                    let lock_popup = ui.make_persistent_id("security_popup");
                    if lock.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(lock_popup));
                    }
                    egui::popup::popup_below_widget(
                        ui,
                        lock_popup,
                        &lock,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            ui.set_max_width(320.0);
                            ui.label(
                                egui::RichText::new("\u{1f512}  Security").strong().size(15.0),
                            );
                            ui.separator();
                            ui.label(egui::RichText::new("What's protected").strong());
                            ui.label("• A 4-digit pairing PIN is required to connect — scanning the QR fills it in automatically.");
                            ui.label("• The PIN changes every time the host starts, unless you choose your own in the Actions menu.");
                            ui.label("• The host only accepts connections while it is running. Once a device has easy connect, closing this window keeps it running in the Dock: quit it from the Dock to stop.");
                            // ⚠️ CORRECTED 2026-08-29 — see the twin comment in
                            // host-windows. The old bullets said the traffic was
                            // unencrypted and the PIN "not encryption"; both
                            // stopped being true on 2026-08-26 when the Noise
                            // tunnel landed, and both contradicted the new About
                            // panel in the same menu.
                            ui.label("• The connection is encrypted end to end, with your PIN as the key — nobody else on the network can read the screen or the keystrokes.");
                            // Keep in step with extender_transport::guard.
                            ui.label("• After three wrong PINs in a row the host stops accepting connections for a while — 1 second, doubling each time, up to 5 minutes — so the PIN can't be guessed quickly.");
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Not fully locked down").strong());
                            ui.label("• The PIN is what the encryption is built on, so anyone who has it (or sees the QR) can connect and control this Mac.");
                            ui.label("• An old client that predates the encryption can still connect in plaintext; the host logs a warning when one does.");
                            ui.label("• A PIN you chose keeps working until you change it, for anyone who has learned it.");
                            ui.label("• That pause is for everyone: while someone keeps guessing, your own devices have to wait too.");
                            ui.label("• A device you allow easy connect can connect without the PIN whenever the host is running, so allow only your own, and untick it under Paired devices if it is lost.");
                            ui.label("• The host listens on all network interfaces on its port.");
                            ui.add_space(6.0);
                            ui.small("Tip: regenerate the PIN (Actions menu) after sharing your screen.");
                        },
                    );
                });
            });

        let page = look::page(dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(page).inner_margin(egui::Margin::symmetric(20.0, 0.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.show_connect(ctx, ui);
                });
            });

        // Draw the enlarged-QR overlay last so it sits above the whole window.
        self.show_qr_overlay(ctx);
    }
}

/// Launch the GUI host window.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([440.0, 720.0])
        .with_title("Universal Screens");
    // ⚠️ On macOS a viewport icon is not a window icon: eframe 0.29 hands it to
    // `NSApplication.setApplicationIconImage`, which REPLACES the Dock and
    // Cmd-Tab icon for as long as the app runs. Fed app-icon.png (full bleed),
    // that drew Screens a size larger than every other app, over the bundle's
    // AppIcon.icns, which is correctly inset on Apple's 824/1024 grid. Inside
    // the .app, pass the empty IconData: eframe reads it as "set nothing"
    // (leaving the icon out instead makes it push egui's own logo). Only an
    // unbundled `cargo run` has no .icns to show, so only that gets the art.
    let bundled = std::env::current_exe()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false);
    if bundled {
        viewport = viewport.with_icon(egui::IconData::default());
    } else if let Some(rgba) = crate::qr::app_icon_rgba(64) {
        viewport = viewport.with_icon(egui::IconData { rgba, width: 64, height: 64 });
    }
    // Started at sign-in for easy connect: serve, with no window, from the Dock.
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
            // "Easy connect was used" notifications (installed app only).
            if background::is_bundled() {
                crate::notify::init();
            }
            // Keep the login item in step: the app may have moved, or easy
            // connect been switched off while it was not running.
            app.sync_sign_in();
            if in_background {
                background::App::hide();
                app.hidden_since = Some(Instant::now());
            }
            #[cfg_attr(not(debug_assertions), allow(unused_mut))]
            let mut autostart = app.auto_connect || in_background;
            // Debug builds only: SCREENS_OPEN_KB=list (or an article id, and
            // SCREENS_KB_LANGUAGE=fr for a language) opens the knowledge base
            // at start, so the reader can be screenshotted without clicking
            // through Actions ▸ Advanced. It also skips auto-start, so a
            // screenshot run opens no port and advertises nothing on the LAN
            // (without touching the saved auto_connect setting).
            #[cfg(debug_assertions)]
            if let Ok(target) = std::env::var("SCREENS_OPEN_KB") {
                if let Ok(lang) = std::env::var("SCREENS_KB_LANGUAGE") {
                    app.knowledge.language = lang;
                }
                app.knowledge.open_article(&target);
                autostart = false;
            }
            if autostart {
                app.start(&cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string().into())
}







/// The best LAN address for a phone or another computer to reach.
///
/// ⚠️ The default-route address is the wrong answer when a VPN owns the default
/// route: with ProtonVPN on, this Mac showed 10.2.0.2 (its `utun` tunnel) while
/// the laptop beside it could only reach 192.168.4.20 on Ethernet (2026-11-18).
/// The Windows and Linux hosts had already been fixed for the same reason. So a
/// private address on a real interface wins, and the route trick is the fallback.
fn best_lan_ip() -> Option<String> {
    let route = primary_lan_ip();
    let candidates: Vec<(String, Ipv4Addr)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.is_oper_up())
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) => Some((i.name, v4.ip)),
            _ => None,
        })
        .collect();
    pick_lan_ip(&candidates, route)
        .or(route)
        .map(|ip| ip.to_string())
}

/// Interface-name prefixes that are never the way another device reaches this
/// Mac: VPN tunnels (`utun`, `ipsec`, `ppp`), AirDrop/AWDL (`awdl`, `llw`),
/// bridges and the odd built-in pseudo-devices.
const VIRTUAL_IFACES: &[&str] =
    &["lo", "utun", "ipsec", "ppp", "tun", "tap", "awdl", "llw", "bridge", "gif", "stf", "anpi", "ap"];

/// Pick the address to show from `(interface, address)` pairs. A private
/// address on a real interface wins; among several (Ethernet and Wi-Fi both
/// up) the default-route one is kept if it qualifies, else the first by
/// interface name, so `en0` beats `en1`. Split out from [`best_lan_ip`] so
/// the choice is testable without a network.
fn pick_lan_ip(candidates: &[(String, Ipv4Addr)], route: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    let mut real: Vec<&(String, Ipv4Addr)> = candidates
        .iter()
        .filter(|(name, ip)| {
            !VIRTUAL_IFACES.iter().any(|p| name.starts_with(p))
                && ip.is_private()
                && !ip.is_link_local()
        })
        .collect();
    if let Some(r) = route {
        if real.iter().any(|(_, ip)| *ip == r) {
            return Some(r);
        }
    }
    real.sort_by(|a, b| a.0.cmp(&b.0));
    real.first().map(|(_, ip)| *ip)
}

/// The address of the default-route interface (no packets are sent).
fn primary_lan_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}

#[cfg(test)]
mod lan_ip_tests {
    use super::*;

    fn c(name: &str, ip: &str) -> (String, Ipv4Addr) {
        (name.to_owned(), ip.parse().unwrap())
    }

    #[test]
    fn a_vpn_on_the_default_route_is_passed_over() {
        let ifs = [c("lo0", "127.0.0.1"), c("en0", "192.168.4.20"), c("utun6", "10.2.0.2")];
        let got = pick_lan_ip(&ifs, Some("10.2.0.2".parse().unwrap()));
        assert_eq!(got, Some("192.168.4.20".parse().unwrap()));
    }

    #[test]
    fn the_default_route_wins_when_it_is_a_real_interface() {
        let ifs = [c("en0", "192.168.4.20"), c("en1", "192.168.1.7")];
        let got = pick_lan_ip(&ifs, Some("192.168.1.7".parse().unwrap()));
        assert_eq!(got, Some("192.168.1.7".parse().unwrap()));
    }

    #[test]
    fn otherwise_the_first_real_interface_by_name() {
        let ifs = [c("en1", "10.0.0.5"), c("en0", "172.16.0.9"), c("bridge100", "192.168.64.1")];
        assert_eq!(pick_lan_ip(&ifs, None), Some("172.16.0.9".parse().unwrap()));
    }

    #[test]
    fn link_local_and_public_addresses_are_not_offered() {
        let ifs = [c("en0", "169.254.3.4"), c("en1", "81.2.69.160")];
        assert_eq!(pick_lan_ip(&ifs, None), None);
    }
}









