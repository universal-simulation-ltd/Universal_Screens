//! The Linux host's control window (egui/eframe).
//!
//! ⚠️ **This is deliberately NOT a third copy of `host-windows/src/gui.rs`.**
//! That file and its macOS twin are ~1,500 lines each and have already drifted
//! ~1,000 lines apart; `docs/LINUX-HOST.md` §6 argues the shared shell should be
//! extracted into a `host-ui` crate *before* a third host exists. Forking it
//! again here would have made that argument three times as expensive to act on,
//! so this window implements the connect flow and nothing else — no suite
//! navbar, no changelog popup, no profile disc, no nearby orbit. When `host-ui`
//! lands, this file adopts it rather than being reconciled with two others.
//!
//! What it does carry is the part a Linux user needs and the other two hosts
//! don't: an up-front `/dev/uinput` permission check. Without it the first
//! symptom of a missing udev rule is a phone that connects, says "connected",
//! and moves no slides.
//!
//! ⚠️ **It takes exactly TWO things from `host-ui`: `about_panel`** (added
//! 2026-08-29 with the suite-wide "About this app") **and the PIN** —
//! `startup_pin` and `OwnPinEditor` (2026-09-11). That is not the adoption
//! described above and does not start it — the chrome is still this file's own.
//! The panel is shared because it makes *claims about the product* (what
//! happens to your screen, the licence, the version), and a claim that can
//! drift between platforms is worse than a little duplication of layout. The
//! PIN is shared because it is the encryption key: this file had its own
//! clock-seeded `gen_pin`, one of three, and the other two gave 9 and 90
//! possible PINs.

use std::net::{TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use extender_host_ui::{
    about_panel, easy_connect_in_use, startup_pin, BackgroundPrefs, OwnPinChange, OwnPinEditor, BACKGROUND_KEY,
    OWN_PIN_KEY,
};

use crate::inject::{self, UinputStatus};
use extender_host_ui::look::{self, Icon, Rank};
use crate::{background, capture, firewall, wifi, HostEvent};

/// Default listen port; the first free one at or after it is used.
const BASE_PORT: u16 = 9000;
const OPENSOURCE_URL: &str = "https://opensource.unisim.co.uk/screens";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// This platform's installer, picked out of the update feed.
const EXT: &str = ".AppImage";
/// How often to look for the network while there is no address to show.
const NETWORK_RETRY: Duration = Duration::from_secs(5);

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Started at sign-in for easy connect: serve, minimised.
    let in_background = extender_host_ui::started_in_background();
    // One copy at a time: a second launch brings the first one's window back.
    let later_copies = match background::claim(in_background) {
        background::Claim::First(listener) => listener,
        background::Claim::AlreadyRunning => return Ok(()),
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([440.0, 760.0])
        // A floor under the size eframe restores: a window saved while minimised
        // or hidden came back as a 64-point box in the corner (seen 2026-12-22).
        .with_min_inner_size([380.0, 520.0])
        .with_title("Universal Screens");
    if let Some(rgba) = crate::qr::app_icon_rgba(64) {
        viewport = viewport.with_icon(egui::IconData { rgba, width: 64, height: 64 });
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Universal Screens Host",
        options,
        Box::new(move |cc| {
            let mut app = HostApp::new(cc);
            if let Some(listener) = later_copies {
                let ctx = cc.egui_ctx.clone();
                background::on_second_copy(listener, move || background::show_window(&ctx));
            }
            // Keep the sign-in entry in step: the app may have moved, or easy
            // connect been switched off while it was not running.
            app.sync_sign_in();
            if in_background {
                app.start(&cc.egui_ctx);
                app.minimise_soon = true;
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string().into())
}

struct HostApp {
    /// Theme override. `Some(false)` = light, `Some(true)` = dark, `None` =
    /// follow the desktop. **Light is the default** until the user chooses
    /// otherwise — the suite-wide rule.
    dark_mode: Option<bool>,
    /// Set once the listener thread is running.
    running: bool,
    /// Signals the listener thread to stop.
    stop: Arc<AtomicBool>,
    /// The bound port and the LAN address a phone should dial.
    port: u16,
    ip: Option<String>,
    /// The 4-digit pairing PIN: your own, or regenerated each time the host starts.
    pin: u32,
    /// "Use my own PIN": kept across restarts when set; `None` (the default)
    /// means a fresh PIN every start. See host-ui's `OwnPinEditor`.
    own_pin: Option<u32>,
    own_pin_editor: OwnPinEditor,
    /// "Paired devices": who reconnects without the PIN, and Forget. See
    /// host-ui's `pairing` module.
    paired_panel: extender_host_ui::PairedDevicesPanel,
    /// "Remote access": the shared panel the Windows and macOS hosts use, so
    /// the code's lifetime and the copy cannot drift by platform.
    remote: extender_host_ui::RemoteAccessPanel,
    /// "Connected now": who is using this computer, each with Disconnect.
    sessions: extender_host_ui::Sessions,
    /// Latest lifecycle line from the accept loop.
    status: String,
    events: Option<Receiver<String>>,
    /// Checked when the window opens and again on each start.
    uinput: UinputStatus,
    /// Which capture backend this session got, or why it got none - decided once
    /// and cached, because it is an X server round trip and this is a per-frame
    /// UI. `Ok` means slide previews AND the H.264 mirror; `Err` means neither,
    /// which on a Wayland session is expected rather than broken.
    capture: Result<String, String>,
    firewall: firewall::FirewallState,
    wifi: Option<wifi::WifiInfo>,
    peers: Arc<Mutex<Vec<crate::discovery::DiscoveredPeer>>>,
    mdns_ad: Option<crate::discovery::MdnsAd>,
    /// Cached QR textures, keyed by the payload they were built from, so the
    /// codes aren't re-rasterised every frame.
    qr_cache: Vec<(String, egui::TextureHandle)>,
    /// The app icon drawn large as the hero.
    hero_logo: Option<egui::TextureHandle>,
    /// The app icon at bar size.
    bar_logo: Option<egui::TextureHandle>,
    /// Tune this app (James, 2026-12-21, as the Windows host): whether its
    /// window is open, and its two folds.
    tune_open: bool,
    /// "A newer version is out" (host-ui update.rs).
    update: extender_host_ui::UpdateNotice,
    tune_about_open: bool,
    /// Whether "Use my own PIN" is open in the Actions menu. Parts open on a
    /// click, never a hover.
    own_pin_open: bool,
    /// Whether closing the window keeps the host running, and it starts at
    /// sign-in, while a device has easy connect (host-ui's `background`).
    background: BackgroundPrefs,
    /// Started at sign-in: minimise once the window exists. eframe shows it
    /// after its first frame, so a request made before that is lost.
    minimise_soon: bool,
    /// Since when the host has been waiting minimised; `None` once the window
    /// is back in use.
    waiting_since: Option<Instant>,
    /// When the network was last looked for, while there is no address.
    network_checked: Instant,
}

impl HostApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // The desktop's own font where one of the usual ones is installed.
        look::install_fonts(&cc.egui_ctx);
        let storage = cc.storage;
        let own_pin: Option<u32> =
            storage.and_then(|s| eframe::get_value::<Option<u32>>(s, OWN_PIN_KEY)).flatten();
        Self {
            dark_mode: storage
                .and_then(|s| eframe::get_value(s, "dark_mode"))
                .unwrap_or(Some(false)),
            running: false,
            stop: Arc::new(AtomicBool::new(false)),
            port: BASE_PORT,
            ip: best_lan_ip(),
            pin: startup_pin(own_pin),
            own_pin,
            own_pin_editor: OwnPinEditor::default(),
            paired_panel: extender_host_ui::PairedDevicesPanel::default(),
            remote: extender_host_ui::RemoteAccessPanel::default(),
            sessions: extender_host_ui::Sessions::new(),
            status: "Not started".to_owned(),
            events: None,
            uinput: inject::uinput_status(),
            capture: capture::status(),
            firewall: firewall::FirewallState::Inactive,
            wifi: wifi::current_wifi(),
            peers: Arc::new(Mutex::new(Vec::new())),
            mdns_ad: None,
            qr_cache: Vec::new(),
            hero_logo: None,
            bar_logo: None,
            tune_open: false,
            update: extender_host_ui::UpdateNotice::default(),
            tune_about_open: false,
            own_pin_open: false,
            background: storage.and_then(|s| eframe::get_value(s, BACKGROUND_KEY)).unwrap_or_default(),
            minimise_soon: false,
            waiting_since: None,
            network_checked: Instant::now(),
        }
    }

    /// Bind a port and start accepting, on a background thread.
    fn start(&mut self, ctx: &egui::Context) {
        // The last port first, so a restart keeps the address phones have saved.
        let bound = extender_host_ui::listen_on(self.port, true)
            .ok()
            .map(|listener| (listener, self.port))
            .or_else(|| first_free_port(BASE_PORT));
        let Some((listener, port)) = bound else {
            self.status = format!("Couldn't bind a port at or after {BASE_PORT}");
            return;
        };
        self.port = port;
        self.pin = startup_pin(self.own_pin);
        self.ip = best_lan_ip();
        self.uinput = inject::uinput_status();
        self.capture = capture::status();
        self.firewall = firewall::state(port);
        self.wifi = wifi::current_wifi();
        self.stop = Arc::new(AtomicBool::new(false));

        let (tx, rx) = mpsc::channel::<String>();
        self.events = Some(rx);
        let stop = Arc::clone(&self.stop);
        let pin = self.pin;
        let sessions = self.sessions.clone();
        let ctx_for_thread = ctx.clone();
        thread::spawn(move || {
            crate::serve_loop(&listener, &stop, pin, &sessions, &move |event| {
                report(&tx, &ctx_for_thread, event);
            });
        });

        // Discovery: the shared beacon + mDNS advertisement, exactly as the other
        // two hosts do it (the crate is platform-agnostic).
        crate::discovery::start_listener(
            Arc::clone(&self.peers),
            Arc::clone(&self.stop),
            ctx.clone(),
            Arc::new(Mutex::new(self.ip.clone())),
        );
        crate::discovery::start_beacon(crate::host_name(), port, Arc::clone(&self.stop));
        self.mdns_ad = crate::discovery::advertise_mdns(&crate::host_name(), port).ok();

        self.running = true;
        self.status = "Waiting for a client…".to_owned();
    }

    /// Started at sign-in, the host can be up before the Wi-Fi is. Until there
    /// is an address, look again every few seconds, and advertise once it comes.
    fn watch_network(&mut self) {
        if !self.running || self.ip.is_some() || self.network_checked.elapsed() < NETWORK_RETRY {
            return;
        }
        self.network_checked = Instant::now();
        self.ip = best_lan_ip();
        if self.ip.is_some() {
            self.wifi = wifi::current_wifi();
            if let Some(ad) = self.mdns_ad.take() {
                ad.shutdown();
            }
            self.mdns_ad = crate::discovery::advertise_mdns(&crate::host_name(), self.port).ok();
        }
    }

    /// Start at sign-in exactly when a device has easy connect and that has
    /// not been switched off. Called at start and after every change.
    fn sync_sign_in(&self) {
        let wanted = self.background.start_at_sign_in(easy_connect_in_use());
        if let Err(e) = background::set_start_at_sign_in(wanted) {
            eprintln!("could not change starting at sign-in ({e})");
        }
    }

    fn minimise(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        self.waiting_since = Some(Instant::now());
    }

    /// Closing the window keeps the host running, minimised, while a device has
    /// easy connect (and it is serving); otherwise it quits as before. Closed
    /// again while it waits, it quits. The grace period lets the window lose the
    /// focus first.
    fn watch_window(&mut self, ctx: &egui::Context) {
        let (closing, focused) = ctx.input(|i| (i.viewport().close_requested(), i.viewport().focused == Some(true)));
        if focused && self.waiting_since.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
            self.waiting_since = None;
        }
        if closing
            && self.waiting_since.is_none()
            && self.running
            && self.background.keep_running(easy_connect_in_use())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.minimise(ctx);
        } else if self.minimise_soon && ctx.cumulative_pass_nr() > 0 {
            self.minimise_soon = false;
            self.minimise(ctx);
        }
    }

    /// Apply a change from the "Use my own PIN" editor. The PIN is fixed for the
    /// life of one listener, so a running host restarts to enforce it.
    fn apply_own_pin(&mut self, change: OwnPinChange, ctx: &egui::Context) {
        self.own_pin = match change {
            OwnPinChange::Set(pin) => Some(pin),
            OwnPinChange::Cleared => None,
        };
        if self.running {
            // Stop first: start() here doesn't, and would bind a second port.
            self.stop();
            self.start(ctx);
        } else {
            self.pin = startup_pin(self.own_pin);
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Its connections end with it.
        self.sessions.disconnect_all();
        // Withdraw the mDNS advertisement rather than leaving a phone browsing
        // for a host that has gone.
        if let Some(ad) = self.mdns_ad.take() {
            ad.shutdown(); // returns nothing; failure here would only mean it was already gone
        }
        self.running = false;
        self.status = "Stopped".to_owned();
    }

    /// The address a phone dials, e.g. `192.168.1.20:9000`.
    fn host_addr(&self) -> String {
        format!("{}:{}", self.ip.as_deref().unwrap_or("0.0.0.0"), self.port)
    }

    /// Get (or build) the QR texture for `payload`.
    fn qr(&mut self, ctx: &egui::Context, payload: &str) -> Option<egui::TextureHandle> {
        if let Some((_, tex)) = self.qr_cache.iter().find(|(p, _)| p == payload) {
            return Some(tex.clone());
        }
        let image = crate::qr::branded_qr_app(payload)?;
        let tex = ctx.load_texture(payload, image, egui::TextureOptions::LINEAR);
        self.qr_cache.push((payload.to_owned(), tex.clone()));
        Some(tex)
    }
}

impl eframe::App for HostApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "dark_mode", &self.dark_mode);
        eframe::set_value(storage, OWN_PIN_KEY, &self.own_pin);
        eframe::set_value(storage, BACKGROUND_KEY, &self.background);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_theme(match self.dark_mode {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        });

        // Drain lifecycle lines from the accept thread.
        if let Some(rx) = &self.events {
            while let Ok(line) = rx.try_recv() {
                self.status = line;
            }
        }

        // Status lines arrive from background threads, which cannot wake
        // egui; a frame a second lets them show up without the user moving
        // the mouse.
        ctx.request_repaint_after(Duration::from_secs(1));

        self.watch_window(ctx);
        self.watch_network();

        // "Allow easy connect?" for a device that just paired with the code.
        if extender_host_ui::show_easy_connect_question(ctx, "from anywhere on your network, even when this window is closed").is_some() {
            self.sync_sign_in();
        }
        // "Easy connect was used", and the Paired devices window it opens.
        let background = &mut self.background;
        if extender_host_ui::show_easy_connect_notice(ctx, &mut self.paired_panel, |ui, easy| background.ui(ui, easy, "minimised")) {
            self.sync_sign_in();
        }
        if self.paired_panel.take_forgot() {
            self.sessions.disconnect_all();
        }

        look::apply_style(ctx);
        // A window saved while minimised comes back tiny: put it back.
        look::rescue_window_size(ctx, egui::vec2(440.0, 760.0), egui::vec2(380.0, 520.0));
        let dark = ctx.style().visuals.dark_mode;

        // Tune this app, from the Actions menu.
        self.show_tune(ctx);

        // The top bar, drawn as the website's Universal Apps navbar (James,
        // 2026-12-21; see host-ui's look): the app's icon and name on the
        // left, the slanted "Actions" pill on the right.
        if self.bar_logo.is_none() {
            if let Some(rgba) = crate::qr::app_icon_rgba(64) {
                let img = egui::ColorImage::from_rgba_unmultiplied([64, 64], &rgba);
                self.bar_logo = Some(ctx.load_texture("bar-logo", img, egui::TextureOptions::LINEAR));
            }
        }
        egui::TopBottomPanel::top("bar")
            .exact_height(look::NAVBAR_HEIGHT)
            .frame(
                egui::Frame::none()
                    .fill(look::bar_surface(dark))
                    .inner_margin(look::navbar_margin(20.0, 12.0)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let y = ui.max_rect().bottom() + look::NAVBAR_BOTTOM;
                ui.painter().hline(ctx.screen_rect().x_range(), y, egui::Stroke::new(1.0_f32, look::bar_border(dark)));
                ui.horizontal_centered(|ui| {
                    if let Some(tex) = &self.bar_logo {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), egui::vec2(24.0, 24.0))).rounding(6.0));
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Universal Screens").font(look::bold(15.5)).color(look::bar_ink(dark)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // The pill opens its menu on hover, as the website's
                        // (look::hover_menu). The open look comes from last frame.
                        let open_id = ui.make_persistent_id("actions_pill_open");
                        let was_open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
                        let pill = look::nav_pill(ui, "Actions", was_open);
                        let shown = look::hover_menu(&pill, |ui| {
                            ui.set_min_width(220.0);
                            self.actions_menu(ctx, ui);
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(open_id, shown));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(look::page(dark)))
            .show(ctx, |ui| {
                look::page_scroll(ui, 20.0, |ui| {
                    self.home(ui, ctx);
                });
            });
    }
}

impl HostApp {
    /// The home screen, laid out as the phone app's and the other two hosts'
    /// (James, 2026-12-19: "make it look and feel more in keeping with the
    /// iPhone app"). The look lives in host-ui's `look`.
    fn home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let dark = ui.visuals().dark_mode;

        // "A newer version is out", above everything (desktop-apps rule 1.17).
        ui.add_space(12.0);
        self.update.ui(ui, APP_VERSION, EXT);

        // Hero: the app icon, the name, what to do.
        ui.vertical_centered(|ui| {
            ui.add_space(18.0);
            if self.hero_logo.is_none() {
                if let Some(rgba) = crate::qr::app_icon_rgba(192) {
                    let img = egui::ColorImage::from_rgba_unmultiplied([192, 192], &rgba);
                    self.hero_logo = Some(ctx.load_texture("hero-logo", img, egui::TextureOptions::LINEAR));
                }
            }
            if let Some(tex) = &self.hero_logo {
                ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), egui::vec2(88.0, 88.0))).rounding(20.0));
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Universal Screens").font(look::bold(28.0)).color(look::ink(dark)));
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Use your phone as a presentation clicker or trackpad")
                    .size(15.0)
                    .color(look::muted(dark)),
            );
        });
        ui.add_space(14.0);

        // A missing uinput is the silent failure (the phone connects and
        // nothing moves), so while it is missing the check comes first.
        let blocked = self.uinput.problem().is_some();
        if blocked {
            look::group_label(ui, "This computer");
            look::card(ui, |ui| self.readiness_section(ui));
        }

        if self.running {
            self.connect_section(ui, ctx);
        } else {
            look::card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    if look::prominent_button(ui, "Start hosting").clicked() {
                        self.start(ctx);
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(&self.status).size(12.5).color(look::muted(dark)));
                });
            });
        }

        // What this computer can do, and what is in the way.
        if !blocked {
            look::group_label(ui, "This computer");
            look::card(ui, |ui| self.readiness_section(ui));
        }

        // Other hosts on the network. This window cannot show another
        // computer's screen, so they are listed, not buttons.
        let peers = self.peers.lock().map(|p| p.clone()).unwrap_or_default();
        if !peers.is_empty() {
            look::group_label(ui, "Nearby");
            look::card(ui, |ui| {
                for peer in peers {
                    ui.horizontal(|ui| {
                        let (tile, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                        Icon::Nearby.paint(ui.painter(), tile.shrink(5.0), look::accent_text(dark));
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&peer.name).font(look::bold(15.0)).color(look::ink(dark)));
                            ui.label(
                                egui::RichText::new(format!("{}:{}", peer.addr, peer.port))
                                    .size(12.5)
                                    .color(look::muted(dark)),
                            );
                        });
                    });
                }
            });
        }

        if self.running {
            look::group_label(ui, "Or type it in");
            look::card(ui, |ui| {
                ui.label(egui::RichText::new(self.host_addr()).font(look::bold(20.0)).color(look::ink(dark)));
                ui.label(egui::RichText::new(format!("PIN {:04}", self.pin)).size(18.0).color(look::muted(dark)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).size(12.5).color(look::muted(dark)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if look::button(ui, "Stop hosting", Rank::Default).clicked() {
                            self.stop();
                        }
                    });
                });
            });
        }

        if self.running {
            look::group_label(ui, "Connected now");
            look::card(ui, |ui| self.sessions.rows_ui(ui));
        }

        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.hyperlink_to(
                egui::RichText::new("With ♥ from UNISIM.co.uk").size(12.0).color(look::muted(dark)),
                "https://unisim.co.uk",
            );
        });
        ui.add_space(14.0);
    }
}

impl HostApp {
    /// The Actions pill's menu: the host's actions, then Tune this app. The
    /// menu opens on hover; its parts on a click, never a hover (James,
    /// 2026-12-21 and 22).
    fn actions_menu(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.running {
            if ui.button("Restart hosting").clicked() {
                self.stop();
                self.start(ctx);
                ui.close_menu();
            }
        } else if ui.button("Start hosting").clicked() {
            self.start(ctx);
            ui.close_menu();
        }
        if ui.button(if self.own_pin_open { "Use my own PIN  ▾" } else { "Use my own PIN  ›" }).clicked() {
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
        if ui.button("Paired devices…").clicked() {
            extender_host_ui::request_manage_paired();
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Tune this app…").clicked() {
            self.tune_open = true;
            ui.close_menu();
        }
    }

    /// Tune this app: the settings and the rarer things, in one window, as the
    /// web apps' and the Windows host's.
    fn show_tune(&mut self, ctx: &egui::Context) {
        if !self.tune_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Tune this app")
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
            let mut dark = self.dark_mode.unwrap_or(ui.visuals().dark_mode);
            if look::tick(ui, &mut dark, "Dark mode").changed() {
                self.dark_mode = Some(dark);
            }
            let follow = self.dark_mode.is_none();
            if look::radio(ui, follow, "Follow the system theme").clicked() {
                self.dark_mode = None;
            }
        });

        // What was folded under "Advanced" on the home screen until
        // 2026-12-21 (James: "move advanced items into tune this app also").
        look::group_label(ui, "Get the app");
        look::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(tex) = self.qr(ctx, OPENSOURCE_URL) {
                    ui.image((tex.id(), egui::vec2(150.0, 150.0)));
                }
                ui.hyperlink_to(egui::RichText::new(OPENSOURCE_URL).size(12.5), OPENSOURCE_URL);
            });
        });
        // Remote access: the dial-out bridge to the cloud rendezvous.
        // Nothing in it is platform code (web-bridge has no cfg at all),
        // and the host side is a loopback connection to the listener.
        look::group_label(ui, "Remote access");
        look::card(ui, |ui| {
            let port = self.running.then_some(self.port);
            self.remote.ui(ui, port);
        });

        // ⚠️ APP_VERSION is passed IN: see host-ui.
        look::group_label(ui, "Advanced");
        look::card(ui, |ui| {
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

    /// The two things that stop a Linux host working, checked before the user
    /// discovers them the hard way.
    fn readiness_section(&mut self, ui: &mut egui::Ui) {
        // uinput — the one that produces a silent failure.
        match self.uinput.problem() {
            None => {
                ui.label(egui::RichText::new("✔ Input injection ready").color(ok_colour(ui)));
            }
            Some(problem) => {
                ui.colored_label(egui::Color32::from_rgb(0xc0, 0x39, 0x2b), format!("⚠ {problem}"));
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Without this the phone connects but nothing moves.")
                        .small()
                        .weak(),
                );
                ui.collapsing("How to fix it", |ui| {
                    ui.label("Install the udev rule, add yourself to the input group, then log out and back in:");
                    code_row(ui, &format!("echo '{}' | sudo tee {}", inject::UDEV_RULE, inject::UDEV_RULE_PATH));
                    code_row(ui, "sudo usermod -aG input $USER");
                    code_row(ui, "sudo udevadm control --reload-rules && sudo udevadm trigger");
                });
                if look::button(ui, "Check again", Rank::Default).clicked() {
                    self.uinput = inject::uinput_status();
                }
            }
        }

        // Capture — slide previews and the mirror, together. Not an error when
        // it is missing: a Wayland session is a supported configuration that
        // gets a working clicker, and saying so is what stops it reading as a
        // fault. Same "say it once, up front" reasoning as the uinput check.
        ui.add_space(6.0);
        match &self.capture {
            Ok(backend) => {
                ui.label(
                    egui::RichText::new(format!("✔ Screen mirroring and previews ready ({backend})"))
                        .color(ok_colour(ui)),
                );
            }
            Err(reason) => {
                ui.label(egui::RichText::new(format!("• Screen mirroring off: {reason}")).weak());
                ui.label(
                    egui::RichText::new("The clicker and trackpad are unaffected.").small().weak(),
                );
            }
        }

        // Firewall — only worth a line when it's actually in the way.
        if self.running && !self.firewall.is_ok() {
            ui.add_space(6.0);
            ui.colored_label(
                egui::Color32::from_rgb(0xb8, 0x76, 0x0b),
                format!("⚠ {}", self.firewall.summary()),
            );
            if let Some(cmd) = self.firewall.fix_command(self.port) {
                code_row(ui, &cmd);
                if look::button(ui, "Check again", Rank::Default).clicked() {
                    self.firewall = firewall::state(self.port);
                }
            }
        }
    }

    /// The code to scan, in its own card, and the Wi-Fi it joins.
    fn connect_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let dark = ui.visuals().dark_mode;
        let payload = connect_url(&self.host_addr(), self.pin, self.wifi.as_ref());
        let connect_qr = self.qr(ctx, &payload);
        // What this host can do depends on the session it is in, so the line
        // is built from the capture check rather than being a constant.
        let capability = if self.capture.is_ok() {
            "Your phone becomes a clicker, trackpad or remote control for this computer. \
             No app yet? Scan with the phone's camera and it takes you there."
        } else {
            "Your phone becomes a clicker or trackpad for this computer (screen mirroring needs an X11 session). \
             No app yet? Scan with the phone's camera and it takes you there."
        };
        look::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(tex) = connect_qr {
                    ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), egui::vec2(200.0, 200.0))).rounding(14.0));
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new(capability).color(look::muted(dark)));
            });
        });

        // ⚠️ The code above only joins the Wi-Fi for a phone that already has
        // the app (it reads the fragment and calls WifiNetworkSpecifier). A
        // phone using its plain camera needs the standard `WIFI:` payload, so
        // offer that separately, and only when nmcli actually gave up a key,
        // since a QR claiming "no password" for a WPA network just fails to join.
        let wifi = self.wifi.clone();
        look::group_label(ui, "Network");
        look::card(ui, |ui| match &wifi {
            Some(w) => {
                ui.label(egui::RichText::new(&w.ssid).font(look::bold(15.0)).color(look::ink(dark)));
                let key = w
                    .masked_password()
                    .map(|m| format!("Password: {m}"))
                    .unwrap_or_else(|| "Password not readable".to_owned());
                ui.label(egui::RichText::new(key).color(look::muted(dark)));
                if w.password.is_some() {
                    let payload = w.qr_payload();
                    ui.collapsing("Join this Wi-Fi (scan with the camera)", |ui| {
                        if let Some(tex) = self.qr(ctx, &payload) {
                            ui.vertical_centered(|ui| {
                                ui.image((tex.id(), egui::vec2(140.0, 140.0)));
                            });
                        }
                    });
                }
            }
            None => {
                ui.label(
                    egui::RichText::new("Wi-Fi network unknown: make sure the phone is on the same network.")
                        .color(look::muted(dark)),
                );
            }
        });
    }
}

/// Forward a lifecycle event to the GUI thread as a display string.
fn report(tx: &Sender<String>, ctx: &egui::Context, event: HostEvent) {
    let line = match event {
        HostEvent::Waiting => "Waiting for a client…".to_owned(),
        HostEvent::Connected { peer, platform } => {
            format!("Connected: {} ({peer})", platform_display(platform))
        }
        HostEvent::Disconnected(peer) => format!("Disconnected ({peer})"),
        HostEvent::Error(msg) => msg,
    };
    let _ = tx.send(line);
    ctx.request_repaint();
}

fn platform_display(p: extender_protocol::ClientPlatform) -> &'static str {
    use extender_protocol::ClientPlatform as P;
    match p {
        P::Windows => "Windows",
        P::Macos => "macOS",
        P::Linux => "Linux",
        P::Android => "Android",
        P::Ios => "iOS",
        P::Unknown => "Unknown device",
    }
}

fn ok_colour(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        egui::Color32::from_rgb(0x5c, 0xb8, 0x5c)
    } else {
        egui::Color32::from_rgb(0x2d, 0x7a, 0x2d)
    }
}

/// A monospace command with a copy button — the shape every fix in this window
/// takes, because none of them are things the app should run itself.
fn code_row(ui: &mut egui::Ui, cmd: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(cmd).monospace().small());
        if look::chip(ui, "Copy").clicked() {
            ui.output_mut(|o| o.copied_text = cmd.to_owned());
        }
    });
}

/// The deep link a phone scans: opens the app if installed (App Links), else the
/// download page. Identical in shape to the Windows host's, so one client build
/// reads both.
///
/// ⚠️ Nothing secret goes before the `#`: without the app this opens as a web
/// page, and the server receives everything up to there.
fn connect_url(host: &str, pin: u32, wifi: Option<&wifi::WifiInfo>) -> String {
    let (ip, port) = host.rsplit_once(':').unwrap_or((host, "9000"));
    let mut s = format!(
        "https://opensource.unisim.co.uk/screens/connect?host={}&port={}#pin={:04}",
        pe(ip),
        pe(port),
        pin,
    );
    if let Some(wifi) = wifi {
        s.push_str("&ssid=");
        s.push_str(&pe(&wifi.ssid));
        s.push_str("&auth=");
        s.push_str(&pe(&wifi.auth));
        if let Some(p) = &wifi.password {
            s.push_str("&pass=");
            s.push_str(&pe(p));
        }
    }
    s
}

/// Percent-encode a query-string value (everything outside the RFC 3986
/// unreserved set), so SSIDs/passwords with spaces or symbols survive the QR.
fn pe(s: &str) -> String {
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

/// Bind the first free port at or after `start`, so the host "just works" even
/// when the default port is taken.
fn first_free_port(start: u16) -> Option<(TcpListener, u16)> {
    (start..start.saturating_add(50))
        .find_map(|port| TcpListener::bind(("0.0.0.0", port)).ok().map(|l| (l, port)))
}

/// The best LAN address for a phone to reach.
///
/// ⚠️ The default-route address is the wrong answer when a VPN owns the default
/// route (the Windows host hit exactly this with ProtonVPN) or when Docker's
/// bridge is up — both hand out an address the phone cannot reach. So real
/// interfaces are preferred first, by name, and the route trick is the fallback.
fn best_lan_ip() -> Option<String> {
    if let Ok(out) = std::process::Command::new("ip")
        .args(["-o", "-4", "addr", "show", "scope", "global"])
        .output()
    {
        if let Some(ip) = pick_lan_ip(&String::from_utf8_lossy(&out.stdout)) {
            return Some(ip);
        }
    }
    primary_lan_ip()
}

/// Interface-name prefixes that are never the way a phone reaches this machine.
const VIRTUAL_IFACES: &[&str] =
    &["docker", "veth", "br-", "virbr", "tun", "tap", "wg", "zt", "lo"];

/// Pick the first address on a real interface from `ip -o -4 addr show` output.
/// Split out from [`best_lan_ip`] so the filtering is testable without a NIC.
fn pick_lan_ip(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let _index = fields.next()?;
        let iface = fields.next()?;
        if VIRTUAL_IFACES.iter().any(|p| iface.starts_with(p)) {
            return None;
        }
        // … inet 192.168.1.20/24 brd …
        let addr = fields.skip_while(|f| *f != "inet").nth(1)?;
        let ip = addr.split('/').next()?;
        (ip.parse::<std::net::Ipv4Addr>().is_ok()).then(|| ip.to_owned())
    })
}

/// The IP of the default-route interface (no packets are sent). `None` if down.
fn primary_lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_url_carries_host_port_and_padded_pin() {
        let url = connect_url("192.168.1.20:9000", 42, None);
        assert!(url.contains("host=192.168.1.20"));
        assert!(url.contains("port=9000"));
        assert!(url.ends_with("&port=9000#pin=0042"), "{url}");
    }

    #[test]
    fn the_pin_and_wifi_credentials_go_in_the_fragment() {
        let w = wifi::WifiInfo {
            ssid: "My Net".to_owned(),
            password: Some("p@ss word".to_owned()),
            auth: "WPA".to_owned(),
        };
        let url = connect_url("10.0.0.5:9001", 1234, Some(&w));
        let (query, fragment) = url.split_once('#').expect("credentials must be after the #");
        // The server must never see these: nothing secret before the fragment.
        assert!(!query.contains("pin") && !query.contains("1234"), "{url}");
        assert!(fragment.starts_with("pin=1234&"), "{url}");
        assert!(!query.contains("p%40ss"));
        assert!(fragment.contains("ssid=My%20Net"));
        assert!(fragment.contains("pass=p%40ss%20word"));
        assert!(fragment.contains("auth=WPA"));
    }

    #[test]
    fn percent_encoding_leaves_unreserved_characters_alone() {
        assert_eq!(pe("abc-123_x.y~z"), "abc-123_x.y~z");
        assert_eq!(pe("a b&c"), "a%20b%26c");
    }

    #[test]
    fn lan_ip_skips_docker_and_vpn_interfaces() {
        let out = "\
1: lo    inet 127.0.0.1/8 scope host lo\\       valid_lft forever
2: docker0    inet 172.17.0.1/16 brd 172.17.255.255 scope global docker0\\       valid_lft forever
3: tun0    inet 10.8.0.2/24 scope global tun0\\       valid_lft forever
4: wlan0    inet 192.168.1.20/24 brd 192.168.1.255 scope global dynamic wlan0\\       valid_lft 1234sec
";
        // Not the Docker bridge and not the VPN tunnel — the one the phone can reach.
        assert_eq!(pick_lan_ip(out), Some("192.168.1.20".to_owned()));
    }

    #[test]
    fn lan_ip_is_none_when_only_virtual_interfaces_exist() {
        let out = "2: docker0    inet 172.17.0.1/16 scope global docker0\\       valid_lft forever\n";
        assert_eq!(pick_lan_ip(out), None);
    }
}
