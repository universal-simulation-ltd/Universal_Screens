//! A Universal ID on the desktop hosts — sign in, stay signed in, sign out
//! (James, 2026-09-17: "go ahead with screens account").
//!
//! ⚠️ **Identity only here, and that is not an omission.** The phone and
//! browser clients sync their saved machines to the account
//! (`screens_saved_hosts`, migration 0178), because those are the clients that
//! keep a list of machines to connect TO. A host IS the machine — its
//! `RecentConn` list is who connected to it, which belongs to this computer and
//! not to a person — so there is nothing here to follow an account around.
//! The desktop hosts send no usage or presence data to UNI·SIM at all; signing
//! in only talks to the sign-in service.
//!
//! The flow is the suite's email one-time code, **login only**: a Universal ID
//! is created on the hub (app.unisim.co.uk), never here, so a typo cannot mint
//! a stray account. `apps/web/src/account.js` is the same thing in JavaScript;
//! keep the two in step.
//!
//! ⚠️ Everything is best-effort and off the UI thread. A host on a LAN with no
//! route out is normal, and it must keep working exactly as it does today.
//!
//! **Where the session is kept** (2026-11-21). The refresh token — the one
//! long-lived credential — goes into the OS credential store (`secret_store.rs`:
//! Keychain, Credential Manager, Secret Service). `session.json` keeps only the
//! address and a note that the token is in the store. The access token is never
//! written down at all: it lives an hour, and the host mints a fresh one from
//! the refresh token on every start.
//!
//! When the store cannot be reached (headless Linux, a locked keychain, a
//! sandbox) the host says so in one log line and writes the file the way it
//! always has, owner-only. A file in that older shape — every host signed in
//! before this change — is moved into the store on the next start and stripped
//! of its tokens, so nobody is signed out by the upgrade.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use crate::secret_store::{OsStore, SecretStore};

const SUPABASE_URL: &str = "https://rygfxgalojojppxmhddo.supabase.co";
const SUPABASE_ANON: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6InJ5Z2Z4Z2Fsb2pvanBweG1oZGRvIiwicm9sZSI6ImFub24iLCJpYXQiOjE3Nzg3NTY4MjUsImV4cCI6MjA5NDMzMjgyNX0.hLy_vt9vY_rdPKF3nL32yAuMCD604E3CH5VM7D7CaNE";

/// `<config dir>/UniversalScreens/session.json`.
fn session_path() -> Option<PathBuf> {
    let dir = dirs::config_dir()?.join("UniversalScreens");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("session.json"))
}

/// Read one string field out of a flat JSON object. The three shapes this file
/// parses are GoTrue's and its own, and two of them have four fields between
/// them — not worth a JSON dependency in the hosts.
fn field(body: &str, name: &str) -> Option<String> {
    let key = format!("\"{name}\"");
    let at = body.find(&key)? + key.len();
    let rest = body[at..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            _ => out.push(c),
        }
    }
    None
}

/// The nested `"user": { … "email": … }` — GoTrue puts an `email` on the user,
/// and `field` would otherwise find whichever came first.
fn user_email(body: &str) -> Option<String> {
    let at = body.find("\"user\"")?;
    field(&body[at..], "email")
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[derive(Clone, Default)]
struct Session {
    access: String,
    refresh: String,
    email: String,
}

/// The marker `session.json` carries when the refresh token is in the store.
const IN_STORE: &str = "\"token_store\":\"os\"";

/// Write `body` to `path`, owner-only from the first byte, via a temporary
/// file so a crash mid-write cannot leave a half-written session behind.
///
/// ⚠️ On Windows the file inherits the user profile's ACL, which is the same
/// promise as 0600 in a different shape.
fn write_private(path: &Path, body: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    // An existing temp file keeps its old mode through `open`; make sure.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(body.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)
}

/// The file when the token is in the store: the address, and where the token went.
fn index_body(email: &str) -> String {
    format!("{{\"email\":\"{}\",{IN_STORE}}}", escape(email))
}

/// The file when it is not: the shape every host wrote before the store, and
/// the fallback now.
fn full_body(s: &Session) -> String {
    format!(
        "{{\"access_token\":\"{}\",\"refresh_token\":\"{}\",\"email\":\"{}\"}}",
        escape(&s.access), escape(&s.refresh), escape(&s.email),
    )
}

/// Put the refresh token in the store and read it back. Only a token that
/// comes back intact may leave the file. `Err` is the store's own wording.
fn put_in_store(store: &dyn SecretStore, refresh: &str) -> Result<(), String> {
    store.set(refresh)?;
    match store.get()? {
        Some(back) if back == refresh => Ok(()),
        _ => Err("the item did not read back".into()),
    }
}

/// The one log line for "the store is not there, so the file is". Never the token.
fn log_fallback(store: &dyn SecretStore, path: &Path, why: &str) {
    eprintln!(
        "Universal ID: {} unavailable ({why}); the session stays in {} (owner-only file)",
        store.name(),
        path.display(),
    );
}

/// Read the saved session, moving a token found in the file into the store.
fn load_session(path: &Path, store: &dyn SecretStore) -> Option<Session> {
    let body = std::fs::read_to_string(path).ok()?;
    let email = field(&body, "email").unwrap_or_default();

    // The token is in the file: written before the store existed, or by a run
    // that could not reach it. Move it, and keep the address where it was.
    if let Some(refresh) = field(&body, "refresh_token") {
        let session = Session {
            access: field(&body, "access_token").unwrap_or_default(),
            refresh,
            email,
        };
        match put_in_store(store, &session.refresh) {
            Ok(()) => match write_private(path, &index_body(&session.email)) {
                Ok(()) => eprintln!("Universal ID: session moved into {}", store.name()),
                // The token is in both places now, which is where it started;
                // the next start tries again.
                Err(e) => eprintln!("Universal ID: could not rewrite {} ({e})", path.display()),
            },
            Err(why) => log_fallback(store, path, &why),
        }
        return Some(session);
    }

    if !body.contains(IN_STORE) {
        return None;
    }
    match store.get() {
        Ok(Some(refresh)) => Some(Session { access: String::new(), refresh, email }),
        // The item is gone (deleted in Keychain Access, say): that is a sign-out,
        // so the file stops claiming otherwise.
        Ok(None) => {
            let _ = std::fs::remove_file(path);
            None
        }
        // Locked, or not reachable this time. Signed out for this run only —
        // nothing is deleted, so the next start can still find it.
        Err(why) => {
            eprintln!("Universal ID: could not read the session from {} ({why})", store.name());
            None
        }
    }
}

/// Save the session (`Some`) or forget it (`None`: sign-out).
fn save_session(path: &Path, store: &dyn SecretStore, s: Option<&Session>) {
    match s {
        None => {
            // Both, always: a fallback run may have left the file holding the
            // token while an older item sits in the store, or the other way round.
            if let Err(why) = store.delete() {
                eprintln!("Universal ID: could not remove the session from {} ({why})", store.name());
            }
            let _ = std::fs::remove_file(path);
        }
        Some(s) => {
            let body = match put_in_store(store, &s.refresh) {
                Ok(()) => index_body(&s.email),
                Err(why) => {
                    log_fallback(store, path, &why);
                    full_body(s)
                }
            };
            if let Err(e) = write_private(path, &body) {
                eprintln!("Universal ID: could not save the session to {} ({e})", path.display());
            }
        }
    }
}

/// Where the session lives: the file, and the store beside it. `None` path —
/// no config folder at all — means nothing is saved, as before.
#[derive(Clone)]
struct Saved {
    path: Option<PathBuf>,
    store: Arc<dyn SecretStore>,
}

impl Saved {
    fn load(&self) -> Option<Session> {
        load_session(self.path.as_deref()?, &*self.store)
    }
    fn save(&self, s: Option<&Session>) {
        if let Some(path) = &self.path {
            save_session(path, &*self.store, s);
        }
    }
}

/// The access token for the shared handle: `None` until one has been minted
/// this run (it is never written down).
fn live_token(s: &Session) -> Option<String> {
    (!s.access.is_empty()).then(|| s.access.clone())
}

/// POST to GoTrue. `Ok(body)` on success, `Err(message)` with GoTrue's own
/// wording on failure — the user typed something, so they get an answer.
fn auth(path: &str, body: String) -> Result<String, String> {
    let response = ureq::post(&format!("{SUPABASE_URL}/auth/v1/{path}"))
        .set("apikey", SUPABASE_ANON)
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(20))
        .send_string(&body);
    match response {
        Ok(res) => {
            let mut text = String::new();
            res.into_reader().take(64 * 1024).read_to_string(&mut text).map_err(|e| e.to_string())?;
            Ok(text)
        }
        Err(ureq::Error::Status(_, res)) => {
            let mut text = String::new();
            let _ = res.into_reader().take(16 * 1024).read_to_string(&mut text);
            Err(field(&text, "error_description")
                .or_else(|| field(&text, "msg"))
                .or_else(|| field(&text, "message"))
                .unwrap_or_else(|| "Sign-in failed.".into()))
        }
        Err(_) => Err("No connection to unisim.co.uk.".into()),
    }
}

/// What the worker thread hands back to the UI thread.
enum Msg {
    CodeSent,
    SignedIn(Session),
    Failed(String),
}

/// The sign-in state the host draws: who is signed in, which stage the dialog
/// is at, and whatever the last attempt said.
pub struct UserAccount {
    session: Arc<Mutex<Option<Session>>>,
    saved: Saved,
    /// The signed-in access token, kept beside the session.
    token: Arc<Mutex<Option<String>>>,
    pub show: bool,
    email: String,
    code: String,
    stage_code: bool,
    busy: bool,
    message: Option<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Default for UserAccount {
    fn default() -> Self {
        Self::new()
    }
}

impl UserAccount {
    pub fn new() -> Self {
        let saved = Saved { path: session_path(), store: Arc::new(OsStore::new()) };
        let token = Arc::new(Mutex::new(None));
        let session = Arc::new(Mutex::new(None));
        let (tx, rx) = channel();
        // Restore the saved session and refresh it once, off the UI thread: the
        // store may be a D-Bus round trip, or a keychain asking for a password.
        // A stored access token would be minutes old at best anyway.
        {
            let session = session.clone();
            let token = token.clone();
            let saved = saved.clone();
            std::thread::Builder::new()
                .name("unisim-account-refresh".into())
                .spawn(move || {
                    let Some(current) = saved.load() else { return };
                    {
                        let mut slot = session.lock().unwrap();
                        // Signed in by hand in the meantime: that one wins.
                        if slot.is_some() {
                            return;
                        }
                        *token.lock().unwrap() = live_token(&current);
                        *slot = Some(current.clone());
                    }
                    match auth(
                        "token?grant_type=refresh_token",
                        format!("{{\"refresh_token\":\"{}\"}}", escape(&current.refresh)),
                    ) {
                        Ok(body) => {
                            if let (Some(access), Some(refresh)) =
                                (field(&body, "access_token"), field(&body, "refresh_token"))
                            {
                                let next = Session {
                                    access: access.clone(),
                                    refresh,
                                    email: user_email(&body).unwrap_or(current.email.clone()),
                                };
                                let mut slot = session.lock().unwrap();
                                // Signed out (or in as someone else) while the
                                // request was out: do not bring this one back.
                                if slot.as_ref().map(|s| &s.refresh) != Some(&current.refresh) {
                                    return;
                                }
                                saved.save(Some(&next));
                                *token.lock().unwrap() = Some(access);
                                *slot = Some(next);
                            }
                        }
                        Err(_) => {
                            // A REFUSED refresh means the session is gone for
                            // good. A failed one (no network) must not sign
                            // anybody out — auth() cannot tell us which this
                            // was, so the benefit of the doubt goes to the
                            // user and the token is simply left as it is.
                        }
                    }
                })
                .ok();
        }
        Self {
            session,
            saved,
            token,
            show: false,
            email: String::new(),
            code: String::new(),
            stage_code: false,
            busy: false,
            message: None,
            tx,
            rx,
        }
    }

    /// The signed-in access token handle.
    pub fn token(&self) -> Arc<Mutex<Option<String>>> {
        self.token.clone()
    }

    /// The signed-in address, for the menu row.
    pub fn email(&self) -> Option<String> {
        self.session.lock().ok()?.as_ref().map(|s| s.email.clone())
    }

    fn drain(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.busy = false;
            match msg {
                Msg::CodeSent => {
                    self.stage_code = true;
                    self.message = Some(format!("We emailed a 6-digit code to {}.", self.email.trim()));
                }
                Msg::SignedIn(s) => {
                    *self.token.lock().unwrap() = Some(s.access.clone());
                    *self.session.lock().unwrap() = Some(s);
                    self.stage_code = false;
                    self.code.clear();
                    self.message = None;
                    self.show = false;
                }
                Msg::Failed(m) => self.message = Some(m),
            }
        }
    }

    fn send_code(&mut self) {
        let email = self.email.trim().to_string();
        if !email.contains('@') {
            self.message = Some("Enter your email address.".into());
            return;
        }
        self.busy = true;
        self.message = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match auth("otp", format!("{{\"email\":\"{}\",\"create_user\":false}}", escape(&email))) {
                Ok(_) => Msg::CodeSent,
                // With create_user false, GoTrue answers an unknown address
                // with "Signups not allowed for otp". Say what that means here.
                Err(e) if e.to_lowercase().contains("not allowed") => Msg::Failed(
                    "No Universal ID for that email. Create one free at app.unisim.co.uk, then sign in here.".into(),
                ),
                Err(e) => Msg::Failed(e),
            };
            let _ = tx.send(msg);
        });
    }

    fn verify(&mut self) {
        let email = self.email.trim().to_string();
        let code = self.code.trim().to_string();
        self.busy = true;
        self.message = None;
        let tx = self.tx.clone();
        let saved = self.saved.clone();
        std::thread::spawn(move || {
            let msg = match auth(
                "verify",
                format!(
                    "{{\"email\":\"{}\",\"token\":\"{}\",\"type\":\"email\"}}",
                    escape(&email), escape(&code),
                ),
            ) {
                Ok(body) => match (field(&body, "access_token"), field(&body, "refresh_token")) {
                    (Some(access), Some(refresh)) => {
                        let s = Session { access, refresh, email: user_email(&body).unwrap_or(email) };
                        saved.save(Some(&s));
                        Msg::SignedIn(s)
                    }
                    _ => Msg::Failed("That code was not accepted.".into()),
                },
                Err(e) => Msg::Failed(e),
            };
            let _ = tx.send(msg);
        });
    }

    pub fn sign_out(&mut self) {
        let token = self.session.lock().unwrap().as_ref().and_then(live_token);
        *self.session.lock().unwrap() = None;
        *self.token.lock().unwrap() = None;
        // On this thread, not a worker: a sign-in straight after must not have
        // its new item deleted by a sign-out that was still on its way.
        self.saved.save(None);
        self.stage_code = false;
        self.code.clear();
        self.message = None;
        if let Some(token) = token {
            std::thread::spawn(move || {
                let _ = ureq::post(&format!("{SUPABASE_URL}/auth/v1/logout"))
                    .set("apikey", SUPABASE_ANON)
                    .set("Authorization", &format!("Bearer {token}"))
                    .timeout(Duration::from_secs(10))
                    .call();
            });
        }
    }
}

/// The profile-menu row: "Sign in" or the account, opening the window below.
pub fn account_menu_row(ui: &mut egui::Ui, account: &mut UserAccount) {
    let label = match account.email() {
        Some(email) => format!("👤  {email}"),
        None => "👤  Sign in".to_string(),
    };
    if ui.button(label).clicked() {
        account.show = true;
        ui.close_menu();
    }
}

/// The sign-in window. Call once per frame from the host's `update`.
pub fn show_account_window(ctx: &egui::Context, account: &mut UserAccount) {
    account.drain();
    if !account.show {
        return;
    }
    let signed_in = account.email();
    let mut open = true;
    egui::Window::new(if signed_in.is_some() { "Your Universal ID" } else { "Sign in" })
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_max_width(320.0);
            match &signed_in {
                Some(email) => {
                    ui.label(format!("Signed in as {email}."));
                    ui.label(
                        egui::RichText::new(
                            "Nothing about sharing this screen needs an account.",
                        )
                        .small()
                        .weak(),
                    );
                    ui.add_space(8.0);
                    if crate::look::button(ui, "Sign out", crate::look::Rank::Default).clicked() {
                        account.sign_out();
                        account.show = false;
                    }
                }
                None => {
                    ui.label(
                        egui::RichText::new(
                            "Sign in with your Universal ID, the same account as every other \
                             UNI·SIM app. Sharing this screen never needs one.",
                        )
                        .small()
                        .weak(),
                    );
                    ui.add_space(8.0);
                    if account.stage_code {
                        ui.label("Your code");
                        ui.add(egui::TextEdit::singleline(&mut account.code).hint_text("123456"));
                    } else {
                        ui.label("Email address");
                        ui.add(
                            egui::TextEdit::singleline(&mut account.email)
                                .hint_text("you@example.com"),
                        );
                    }
                    if let Some(msg) = &account.message {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(msg).small().color(egui::Color32::from_rgb(0xb9, 0x1c, 0x1c)));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let label = if account.stage_code { "Sign in" } else { "Email me a code" };
                        if crate::look::button_enabled(ui, !account.busy, label, crate::look::Rank::Primary).clicked() {
                            if account.stage_code {
                                account.verify();
                            } else {
                                account.send_code();
                            }
                        }
                        if account.stage_code && crate::look::button(ui, "Use a different email", crate::look::Rank::Quiet).clicked() {
                            account.stage_code = false;
                            account.code.clear();
                            account.message = None;
                        }
                    });
                }
            }
        });
    if !open {
        account.show = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fields_gotrue_returns() {
        let body = r#"{"access_token":"a.b.c","token_type":"bearer","expires_in":3600,
          "refresh_token":"r-1","user":{"id":"u-1","email":"someone@unisim.co.uk"}}"#;
        assert_eq!(field(body, "access_token").as_deref(), Some("a.b.c"));
        assert_eq!(field(body, "refresh_token").as_deref(), Some("r-1"));
        // ⚠️ The nested user's email, not any earlier "email" in the body.
        assert_eq!(user_email(body).as_deref(), Some("someone@unisim.co.uk"));
        assert_eq!(field(body, "nothing_here"), None);
    }

    #[test]
    fn an_error_body_is_not_mistaken_for_a_session() {
        let body = r#"{"code":400,"error_code":"otp_disabled","msg":"Signups not allowed for otp"}"#;
        assert_eq!(field(body, "access_token"), None);
        assert_eq!(field(body, "msg").as_deref(), Some("Signups not allowed for otp"));
    }

    #[test]
    fn quotes_and_backslashes_survive_the_round_trip() {
        // An address cannot contain these, but a message or a token could, and
        // a broken escape here would write a file that never parses again.
        assert_eq!(escape(r#"a"b\c"#), r#"a\"b\\c"#);
        let body = format!("{{\"access_token\":\"{}\"}}", escape(r#"a"b"#));
        assert_eq!(field(&body, "access_token").as_deref(), Some(r#"a"b"#));
    }

    // ---- Where the session is kept ------------------------------------------

    /// A stand-in for the OS store: one slot, and a switch for "not reachable".
    #[derive(Default)]
    struct MockStore {
        slot: Mutex<Option<String>>,
        unavailable: bool,
    }

    impl SecretStore for MockStore {
        fn name(&self) -> &'static str {
            "the test store"
        }
        fn get(&self) -> Result<Option<String>, String> {
            if self.unavailable {
                return Err("locked".into());
            }
            Ok(self.slot.lock().unwrap().clone())
        }
        fn set(&self, secret: &str) -> Result<(), String> {
            if self.unavailable {
                return Err("locked".into());
            }
            *self.slot.lock().unwrap() = Some(secret.into());
            Ok(())
        }
        fn delete(&self) -> Result<(), String> {
            if self.unavailable {
                return Err("locked".into());
            }
            *self.slot.lock().unwrap() = None;
            Ok(())
        }
    }

    fn unavailable() -> MockStore {
        MockStore { unavailable: true, ..Default::default() }
    }

    /// A fresh folder per test, so the tests can run side by side.
    fn temp_session(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("screens-account-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("session.json")
    }

    fn session() -> Session {
        Session { access: "a.b.c".into(), refresh: "r-secret-1".into(), email: "someone@unisim.co.uk".into() }
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_new_session_goes_into_the_store_and_the_file_keeps_only_the_address() {
        let path = temp_session("store");
        let store = MockStore::default();
        save_session(&path, &store, Some(&session()));

        assert_eq!(store.slot.lock().unwrap().as_deref(), Some("r-secret-1"));
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(!body.contains("r-secret-1") && !body.contains("a.b.c"), "{body}");
        assert_eq!(field(&body, "email").as_deref(), Some("someone@unisim.co.uk"));
        #[cfg(unix)]
        assert_eq!(mode(&path), 0o600);

        let back = load_session(&path, &store).unwrap();
        assert_eq!(back.refresh, "r-secret-1");
        assert_eq!(back.email, "someone@unisim.co.uk");
        // Never written down: minted again from the refresh token on start.
        assert_eq!(back.access, "");
        assert_eq!(live_token(&back), None);
    }

    #[test]
    fn with_no_store_the_session_stays_in_the_owner_only_file() {
        let path = temp_session("fallback");
        let store = unavailable();
        save_session(&path, &store, Some(&session()));

        let body = std::fs::read_to_string(&path).unwrap();
        assert_eq!(body, full_body(&session()), "today's shape, unchanged");
        #[cfg(unix)]
        assert_eq!(mode(&path), 0o600);

        let back = load_session(&path, &store).unwrap();
        assert_eq!((back.access.as_str(), back.refresh.as_str()), ("a.b.c", "r-secret-1"));
        // Still in the file: nothing moved, nothing lost.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), body);
    }

    #[test]
    fn an_existing_file_moves_into_the_store_without_signing_anyone_out() {
        let path = temp_session("migrate");
        // Exactly what every host signed in before the store wrote.
        let old = r#"{"access_token":"a.b.c","refresh_token":"r-secret-1","email":"someone@unisim.co.uk"}"#;
        std::fs::write(&path, old).unwrap();
        let store = MockStore::default();

        let first = load_session(&path, &store).unwrap();
        assert_eq!(first.refresh, "r-secret-1");
        assert_eq!(first.access, "a.b.c", "this run still has the token it found");
        assert_eq!(store.slot.lock().unwrap().as_deref(), Some("r-secret-1"));

        let body = std::fs::read_to_string(&path).unwrap();
        assert!(!body.contains("r-secret-1") && !body.contains("a.b.c"), "{body}");
        assert_eq!(body, index_body("someone@unisim.co.uk"));
        #[cfg(unix)]
        assert_eq!(mode(&path), 0o600);

        // And the next start reads it from the store.
        let second = load_session(&path, &store).unwrap();
        assert_eq!((second.refresh.as_str(), second.email.as_str()), ("r-secret-1", "someone@unisim.co.uk"));
    }

    #[test]
    fn a_file_that_cannot_move_is_left_exactly_as_it_was() {
        let path = temp_session("migrate-fallback");
        let old = r#"{"access_token":"a.b.c","refresh_token":"r-secret-1","email":"someone@unisim.co.uk"}"#;
        std::fs::write(&path, old).unwrap();

        let s = load_session(&path, &unavailable()).unwrap();
        assert_eq!(s.refresh, "r-secret-1");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
    }

    #[test]
    fn a_store_that_does_not_read_back_keeps_the_file() {
        /// Accepts the write, returns something else.
        struct Forgetful;
        impl SecretStore for Forgetful {
            fn name(&self) -> &'static str {
                "a forgetful store"
            }
            fn get(&self) -> Result<Option<String>, String> {
                Ok(None)
            }
            fn set(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn delete(&self) -> Result<(), String> {
                Ok(())
            }
        }
        let path = temp_session("forgetful");
        save_session(&path, &Forgetful, Some(&session()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), full_body(&session()));
    }

    #[test]
    fn sign_out_deletes_the_stored_item_and_the_file() {
        let path = temp_session("sign-out");
        let store = MockStore::default();
        save_session(&path, &store, Some(&session()));
        save_session(&path, &store, None);
        assert_eq!(*store.slot.lock().unwrap(), None);
        assert!(!path.exists());
        assert!(load_session(&path, &store).is_none());
    }

    #[test]
    fn sign_out_with_no_store_still_removes_the_file() {
        let path = temp_session("sign-out-fallback");
        let store = unavailable();
        save_session(&path, &store, Some(&session()));
        save_session(&path, &store, None);
        assert!(!path.exists());
    }

    #[test]
    fn an_item_deleted_by_hand_is_a_sign_out() {
        let path = temp_session("deleted");
        let store = MockStore::default();
        save_session(&path, &store, Some(&session()));
        store.delete().unwrap();
        assert!(load_session(&path, &store).is_none());
        assert!(!path.exists(), "the file no longer claims a session");
    }

    #[test]
    fn a_locked_store_signs_out_for_this_run_only() {
        let path = temp_session("locked");
        let store = MockStore::default();
        save_session(&path, &store, Some(&session()));
        let index = std::fs::read_to_string(&path).unwrap();

        let locked = MockStore { slot: Mutex::new(store.slot.lock().unwrap().clone()), unavailable: true };
        assert!(load_session(&path, &locked).is_none());
        // Nothing deleted: unlocked, the next start finds it.
        assert_eq!(std::fs::read_to_string(&path).unwrap(), index);
        assert_eq!(load_session(&path, &store).unwrap().refresh, "r-secret-1");
    }

    /// The real OS store, under a throwaway account name — never the real
    /// session's item. Ignored by default: CI runners have no unlocked keychain
    /// or session bus. Run by hand with
    /// `cargo test -p extender-host-ui -- --ignored the_real_os_store`.
    #[test]
    #[ignore]
    fn the_real_os_store_round_trip() {
        let store = OsStore::named(crate::secret_store::SERVICE, "universal-id-selftest");
        let path = temp_session("live");
        let old = r#"{"access_token":"a.b.c","refresh_token":"r-selftest","email":"selftest@unisim.co.uk"}"#;
        std::fs::write(&path, old).unwrap();

        let s = load_session(&path, &store).unwrap();
        assert_eq!(s.refresh, "r-selftest");
        assert_eq!(store.get().unwrap().as_deref(), Some("r-selftest"), "moved into {}", store.name());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("r-selftest"));
        assert_eq!(load_session(&path, &store).unwrap().refresh, "r-selftest");

        save_session(&path, &store, None);
        assert_eq!(store.get().unwrap(), None, "sign-out removed the item");
        assert!(!path.exists());
    }
}
