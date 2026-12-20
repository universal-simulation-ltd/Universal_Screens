//! Linux: what has the keyboard focus, read over AT-SPI, the desktop's
//! accessibility bus (D-Bus). Rects are in X screen pixels, the root window's
//! coordinates the host captures and points in.
//!
//! AT-SPI has no "what is focused" call: toolkits announce focus changes as
//! `StateChanged("focused")` signals, so a listener thread follows them and
//! each query asks the last focused object for its frame, state and caret.
//!
//! ⚠️ It answers only for apps that talk to the accessibility bus. GTK apps
//! (GNOME's own, Firefox) do by default. Qt and Chromium/Electron apps do only
//! once a screen reader or the desktop's accessibility switch has turned it on,
//! which this host leaves alone: elsewhere nothing is focused and the phone's
//! keyboard button works as before.

use std::future::Future;
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::Duration;

use async_io::Timer;
use futures_lite::{future, StreamExt};
use zbus::message::Type as MessageType;
use zbus::zvariant::{DynamicType, OwnedObjectPath, OwnedValue, Structure, Type, Value};
use zbus::{Connection, MatchRule, MessageStream};

use crate::{Focused, Rect};

/// Longest wait for any one app's answer: a hung app must not hold the watcher.
const TIMEOUT: Duration = Duration::from_millis(500);
/// `ATSPI_STATE_EDITABLE`, a bit in the first word of `GetState`'s answer.
const STATE_EDITABLE: u32 = 7;
/// `ATSPI_COORD_TYPE_SCREEN`.
const SCREEN: u32 = 0;

/// `SCREENS_FOCUS_DEBUG=1` logs what the bus says, for finding out why an app
/// isn't followed.
fn debug() -> bool {
    std::env::var_os("SCREENS_FOCUS_DEBUG").is_some()
}

/// The focused object: its app's bus name and its object path.
type Target = (String, OwnedObjectPath);

pub(crate) struct Query {
    conn: Option<Connection>,
    focused: Arc<Mutex<Option<Target>>>,
}

impl Query {
    pub(crate) fn new() -> Self {
        let focused = Arc::new(Mutex::new(None));
        let conn = match async_io::block_on(within(connect())) {
            Some(Ok(conn)) => Some(conn),
            other => {
                if debug() {
                    eprintln!("focus: no accessibility bus: {:?}", other.map(|r| r.err()));
                }
                None
            }
        };
        if let Some(conn) = &conn {
            let (conn, focused) = (conn.clone(), Arc::downgrade(&focused));
            thread::Builder::new()
                .name("atspi-focus".into())
                .spawn(move || listen(conn, focused))
                .ok();
        }
        Self { conn, focused }
    }

    pub(crate) fn focused(&mut self) -> Focused {
        let Some(conn) = &self.conn else { return Focused::default() };
        let Some(target) = self.focused.lock().ok().and_then(|t| t.clone()) else {
            return Focused::default();
        };
        let now = async_io::block_on(describe(conn, &target)).unwrap_or_default();
        if debug() {
            eprintln!("focus: {target:?} -> {now:?}");
        }
        now
    }
}

/// `fut`, or `None` once [`TIMEOUT`] has passed.
async fn within<T>(fut: impl Future<Output = T>) -> Option<T> {
    future::or(async { Some(fut.await) }, async {
        Timer::after(TIMEOUT).await;
        None
    })
    .await
}

/// The accessibility bus (its address comes from the session bus), with the
/// focus changes asked for: toolkits skip events nobody has registered for.
async fn connect() -> zbus::Result<Connection> {
    let session = Connection::session().await?;
    let reply = session
        .call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &())
        .await?;
    let address: String = reply.body().deserialize()?;
    let bus = zbus::connection::Builder::address(address.as_str())?.build().await?;
    let event = "object:state-changed:focused";
    let registry = |body| {
        let bus = bus.clone();
        async move {
            bus.call_method(
                Some("org.a11y.atspi.Registry"),
                "/org/a11y/atspi/registry",
                Some("org.a11y.atspi.Registry"),
                "RegisterEvent",
                &body,
            )
            .await
        }
    };
    // at-spi2-core 2.46 added two arguments; older registries take one.
    let newer = within(registry((event, Vec::<String>::new(), String::new()))).await;
    if debug() {
        eprintln!("focus: RegisterEvent (3 args): {:?}", newer.as_ref().map(|r| r.as_ref().err()));
    }
    if !matches!(newer, Some(Ok(_))) {
        let _ = within(async {
            bus.call_method(
                Some("org.a11y.atspi.Registry"),
                "/org/a11y/atspi/registry",
                Some("org.a11y.atspi.Registry"),
                "RegisterEvent",
                &(event,),
            )
            .await
        })
        .await;
    }
    Ok(bus)
}

/// Follows focus changes until the [`Query`] is gone (checked at least once a
/// second, so a session's listener ends with it).
fn listen(conn: Connection, focused: Weak<Mutex<Option<Target>>>) {
    async_io::block_on(async move {
        let Ok(rule) = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface("org.a11y.atspi.Event.Object")
            .and_then(|b| b.member("StateChanged"))
            .map(|b| b.build())
        else {
            return;
        };
        let Ok(mut stream) = MessageStream::for_match_rule(rule, &conn, None).await else { return };
        loop {
            let next = future::or(async { Some(stream.next().await) }, async {
                Timer::after(Duration::from_secs(1)).await;
                None
            })
            .await;
            let Some(slot) = focused.upgrade() else { return };
            let msg = match next {
                None => continue,           // a quiet second
                Some(None) => return,       // the bus went away
                Some(Some(Err(_))) => continue,
                Some(Some(Ok(msg))) => msg,
            };
            let Some((kind, gained)) = state_change(&msg) else {
                if debug() {
                    eprintln!("focus: unreadable StateChanged {:?}", msg.body().signature());
                }
                continue;
            };
            if debug() {
                eprintln!("focus: {kind} {gained} from {:?} {:?}", msg.header().sender(), msg.header().path());
            }
            if kind != "focused" {
                continue;
            }
            let header = msg.header();
            let (Some(sender), Some(path)) = (header.sender(), header.path()) else { continue };
            let target: Target = (sender.to_string(), path.to_owned().into());
            let mut now = match slot.lock() {
                Ok(now) => now,
                Err(_) => return,
            };
            if gained {
                *now = Some(target);
            } else if now.as_ref() == Some(&target) {
                *now = None;
            }
        }
    });
}

/// A `StateChanged` signal's state name and whether it was set. Read as a
/// generic structure: the signal's later arguments differ between versions.
fn state_change(msg: &zbus::Message) -> Option<(String, bool)> {
    let body = msg.body();
    let body: Structure = body.deserialize().ok()?;
    let fields = body.fields();
    let kind = match fields.first()? {
        Value::Str(s) => s.to_string(),
        _ => return None,
    };
    let set = match fields.get(1)? {
        Value::I32(v) => *v != 0,
        _ => return None,
    };
    Some((kind, set))
}

async fn call<B, R>(conn: &Connection, (name, path): &Target, iface: &str, method: &str, body: &B) -> Option<R>
where
    B: serde::Serialize + DynamicType,
    R: serde::de::DeserializeOwned + Type,
{
    let reply = within(conn.call_method(Some(name.as_str()), path.as_str(), Some(iface), method, body))
        .await?
        .ok()?;
    reply.body().deserialize().ok()
}

/// The focused object's frame, whether it is editable, and its caret.
async fn describe(conn: &Connection, target: &Target) -> Option<Focused> {
    let (x, y, w, h): (i32, i32, i32, i32) =
        call(conn, target, "org.a11y.atspi.Component", "GetExtents", &(SCREEN,)).await?;
    if w <= 0 || h <= 0 {
        return None;
    }
    let frame: Rect = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
    let states: Vec<u32> = call(conn, target, "org.a11y.atspi.Accessible", "GetState", &()).await.unwrap_or_default();
    let editable = states.first().is_some_and(|word| word & (1 << STATE_EDITABLE) != 0);
    let caret = if editable { caret(conn, target).await } else { None };
    Some(Focused {
        rect: caret.or((frame.3 < 400.0).then_some(frame)),
        field: editable.then_some(frame),
    })
}

/// The text cursor's rectangle, where the object says.
async fn caret(conn: &Connection, target: &Target) -> Option<Rect> {
    let offset: OwnedValue = call(
        conn,
        target,
        "org.freedesktop.DBus.Properties",
        "Get",
        &("org.a11y.atspi.Text", "CaretOffset"),
    )
    .await?;
    let offset = i32::try_from(offset).ok().filter(|o| *o >= 0)?;
    let (x, y, w, h): (i32, i32, i32, i32) =
        call(conn, target, "org.a11y.atspi.Text", "GetCharacterExtents", &(offset, SCREEN)).await?;
    (h > 0 && (x != 0 || y != 0)).then(|| (f64::from(x), f64::from(y), f64::from(w.max(2)), f64::from(h)))
}
