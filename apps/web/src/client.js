// Browser client — connect screen (mobile-app parity: icon, wordmark, saved
// connections, glyph/label/blurb mode rows) → session screen (canvas + controls).
// Pipeline: Transport (WebSocket) → H264Decoder (WebCodecs) → CanvasRenderer,
// with InputController forwarding mouse/keyboard/touch/gestures.
import { ready, protocol } from "./wasm.js";
import { Transport } from "./transport.js";
import { openChannel, describeFailure } from "./secure.js";
import { RoomTransport } from "./room.js";
import { H264Decoder } from "./decoder.js";
import { CanvasRenderer } from "./renderer.js";
import { InputController } from "./input.js";
import * as saved from "./saved.js";
import * as pairing from "./pairing.js";
import * as account from "./account.js";
import * as savedFile from "./savedFile.js";
import { Awake } from "./awake.js";

// The screen stays on while a session is open.
const awake = new Awake();

// The cloud rendezvous that relays a host ↔ this browser across networks (M8).
// Same origin the host dials (`crates/web-bridge` DEFAULT_ROOM_URL) and the
// receiver page uses.
const ROOM_BASE = "wss://opensource.unisim.co.uk";

// Served from the web (https://opensource.unisim.co.uk/screens/app/) rather
// than from `serve.mjs` on this machine. There, only Remote works: the LAN path
// dials a bridge with ws://, which a browser refuses from an https:// page (and
// the portal's CSP upgrades it to wss://, which no bridge answers); no released
// host runs that bridge anyway; and polling http://<bridge>/peers from a public
// page would trip Chrome's local-network-access prompt every 3 s. So the hosted
// copy shows the Remote row only, with the PIN beside the code.
const HOSTED = location.protocol === "https:"
  && location.hostname !== "localhost" && location.hostname !== "127.0.0.1";

const $ = (id) => document.getElementById(id);

// The three ways to use it, mirroring the mobile apps' mode picker. `capture` is
// the protocol CaptureMode code; `video` whether the host streams; `input`
// whether we forward control. Remote control leads (the "browser as a computer"
// headline), then view-only mirror, then the clicker.
const MODES = [
  { id: "control", glyph: "🕹️", label: "Remote control", blurb: "See the screen and control it (mouse + keys)", capture: 1, video: true, input: true },
  { id: "viewer", glyph: "🪞", label: "Mirror screen", blurb: "Watch the host's screen (view only)", capture: 1, video: true, input: false },
  { id: "clicker", glyph: "👆", label: "Clicker", blurb: "Presentation remote — arrows / Page keys drive slides", capture: 2, video: false, input: true },
];

let transport = null;
let decoder = null;
let renderer = null;
let input = null;
let activeMode = null;
let activeAddr = "";

function log(msg, cls = "") {
  const el = $("log");
  if (!el) return;
  const t = new Date().toISOString().slice(11, 23);
  const line = document.createElement("div");
  if (cls) line.className = cls;
  line.textContent = `${t}  ${msg}`;
  el.appendChild(line);
  el.scrollTop = el.scrollHeight;
}

const status = (msg, cls = "") => { const el = $("connect-status"); el.textContent = msg; el.className = cls; };

// ---- connection feedback (the full-screen overlay) --------------------------
// One screen tells the whole story of an attempt: a spinner while it tries, then
// a tick ("Connected", held for a beat before the session shows through) or a
// cross ("Connection failed", which stays until the user retries or goes home).
//
// ⚠️ The minimum on the spinner is deliberate. A refused connection comes back in
// milliseconds, so without it the attempt flashed past in a frame or two and the
// page was simply back at the start with nothing to read — the failure was easy
// to miss entirely, which is what this exists to fix.
const MIN_CONNECTING_MS = 1200;
const CONNECTED_HOLD_MS = 1100;

/// Bumped per attempt. Every transition passes back the id it started with, so a
/// socket callback from a cancelled or superseded attempt can't repaint a newer
/// one (the same trick the phone clients use for a late connect result).
let connAttempt = 0;
let connStartedAt = 0;
let connPhase = "idle";
let onConnCancel = null;
let onConnRetry = null;

/// Paint the overlay for one phase. `actions` names the buttons to offer.
function connPaint(phase, { title, sub, hint = "", actions = [] }) {
  connPhase = phase;
  const mark = $("conn-mark");
  mark.className = phase === "connected" ? "ok" : phase === "failed" ? "bad" : "busy";
  // The cross is drawn rather than typed: a glyph can't animate stroke by stroke.
  // Rewriting the content each paint is also what restarts the animation, so a
  // retry that fails again plays the sequence a second time.
  if (phase === "failed") {
    mark.innerHTML =
      '<svg class="conn-x" viewBox="0 0 48 48" aria-hidden="true">' +
      '<line x1="16" y1="16" x2="32" y2="32" /><line x1="32" y1="16" x2="16" y2="32" /></svg>';
  } else {
    mark.textContent = phase === "connected" ? "✓" : "";
  }
  $("conn-title").textContent = title;
  $("conn-sub").textContent = sub ?? "";
  $("conn-hint").textContent = hint;
  $("conn-hint").hidden = !hint;
  for (const id of ["conn-retry", "conn-cancel", "conn-home"]) {
    $(id).hidden = !actions.includes(id);
  }
  $("conn-overlay").hidden = false;
}

function connHide() {
  connPhase = "idle";
  $("conn-overlay").hidden = true;
}

/// True while the overlay is still narrating attempt `id` — i.e. a verdict for it
/// is still worth showing (as opposed to a session that got going and later ended).
const connBusy = (id) => id === connAttempt && (connPhase === "connecting" || connPhase === "connected");

/// Start narrating an attempt. `label` is the host being dialled; `onCancel`
/// backs out of one that's taking too long instead of waiting out the timeout.
function connBegin(label, onCancel) {
  connAttempt += 1;
  connStartedAt = Date.now();
  onConnCancel = onCancel;
  onConnRetry = null;
  connPaint("connecting", { title: "Connecting…", sub: label, actions: ["conn-cancel"] });
  return connAttempt;
}

/// Run `fn` once the spinner has had its minimum beat, and only if `id` is still
/// the attempt on screen.
function connSettle(id, fn) {
  if (id !== connAttempt) return;
  const wait = Math.max(0, MIN_CONNECTING_MS - (Date.now() - connStartedAt));
  setTimeout(() => { if (id === connAttempt) fn(); }, wait);
}

function connSucceed(id, sub) {
  connSettle(id, () => {
    connPaint("connected", { title: "Connected", sub });
    // Held, not permanent: the session is already live underneath.
    setTimeout(() => {
      if (id === connAttempt && connPhase === "connected") connHide();
    }, CONNECTED_HOLD_MS);
  });
}

function connFail(id, sub, onRetry) {
  connSettle(id, () => {
    onConnRetry = onRetry;
    connPaint("failed", {
      title: "Connection failed",
      sub,
      hint: "Check that the host app is running and showing its code, that the PIN matches, and that both devices can reach each other.",
      actions: ["conn-retry", "conn-home"],
    });
  });
}

// ---- connect screen --------------------------------------------------------

function renderModes() {
  const box = $("modes");
  box.innerHTML = "";
  for (const m of MODES) {
    const btn = document.createElement("button");
    // A row you tap to open a session: the suite's Orbit corner (BRANDING.md →
    // Boxes, A), row size. The mark is CSS only; see the box block in index.html.
    btn.className = "row-btn u-box u-box--orbit u-box--row";
    btn.innerHTML = `<span class="glyph">${m.glyph}</span><span class="body"><div class="title">${m.label}</div><div class="blurb">${m.blurb}</div></span>`;
    btn.addEventListener("click", () => connect($("addr").value.trim(), m));
    box.appendChild(btn);
  }
}

const DEVICE_GLYPH = { windows: "🪟", macos: "🍎", linux: "🐧", android: "🤖", ios: "📱" };

// ---- Nearby (bridge-discovered hosts, orbit graphic) ------------------------
// The bridge browses DNS-SD on our behalf (a tab can't multicast) and serves
// the current list on GET /peers. Poll it while the connect view is up; render
// each host as a pill orbiting "this device", portal-style. Clicking a pill
// opens Remote control through the bridge's ?host= retarget.

const NEARBY_POLL_MS = 3000;
let nearbyTimer = null;
let lastNearbyJson = "";

async function pollNearby() {
  if (document.body.classList.contains("in-session")) return;
  const bridge = $("addr").value.trim();
  if (!bridge) return;
  let peers = [];
  try {
    const res = await fetch(`http://${bridge}/peers`, { signal: AbortSignal.timeout(2000) });
    if (res.ok) peers = await res.json();
  } catch {
    // Bridge not running / unreachable — treat as "nothing nearby".
  }
  const json = JSON.stringify(peers);
  if (json === lastNearbyJson) return; // don't restart the orbit animation
  lastNearbyJson = json;
  renderNearby(peers);
}

function renderNearby(peers) {
  $("nearby-section").hidden = peers.length === 0;
  const box = $("orbit-peers");
  box.innerHTML = "";
  const period = 48; // seconds per revolution — slow enough to read and click
  peers.forEach((p, i) => {
    const arm = document.createElement("div");
    arm.className = "orbit-arm";
    const pill = document.createElement("button");
    pill.className = "orbit-peer";
    pill.innerHTML = `<span class="pname"></span><span class="paddr"></span>`;
    pill.querySelector(".pname").textContent = p.name || "Host";
    pill.querySelector(".paddr").textContent = `${p.addr}:${p.port}`;
    // Spread the pills evenly: an N° offset is a -(N/360 × period)s delay, on
    // both the arm (rotation) and the pill (counter-rotation).
    const delay = `-${((i / peers.length) * period).toFixed(2)}s`;
    arm.style.animationDelay = delay;
    pill.style.animationDelay = delay;
    pill.addEventListener("click", () => connect($("addr").value.trim(), MODES[0], `${p.addr}:${p.port}`));
    arm.appendChild(pill);
    box.appendChild(arm);
  });
}

function startNearbyPolling() {
  pollNearby();
  nearbyTimer ??= setInterval(pollNearby, NEARBY_POLL_MS);
}

function renderSaved() {
  if (HOSTED) return; // saved entries are LAN addresses — see HOSTED
  const list = saved.load();
  $("saved-section").hidden = list.length === 0;
  const box = $("saved-list");
  box.innerHTML = "";
  for (const h of list) {
    const row = document.createElement("button");
    // Tap to reconnect: an Orbit row, as the mode rows above (BRANDING.md → Boxes, A).
    row.className = "row-btn u-box u-box--orbit u-box--row";
    // Title: the user's friendly name with the host in brackets, e.g.
    // "Office Mac (Kyjams-iMac)"; else just the hostname (or address).
    const base = h.hostname || h.addr;
    const cn = (h.customName ?? "").trim();
    const title = cn ? `${cn} (${base})` : base;
    // ⚠️ Structure by markup, every value by textContent. `title` is the
    // host's own machine name (from its HostInfo — anything on the network can
    // claim any name, including one made of HTML) and the rest arrives by
    // account sync from other devices or in an opened file of saved
    // computers; spliced into innerHTML, a rogue "host" ran script here, on
    // the page that holds the Universal ID session.
    row.innerHTML = `<span class="glyph"></span><span class="body"><div class="title"></div><div class="blurb"></div></span><span class="ren" title="Rename">✎</span><span class="del" title="Forget">×</span>`;
    row.querySelector(".glyph").textContent = Object.hasOwn(DEVICE_GLYPH, h.os) ? DEVICE_GLYPH[h.os] : "🖥️";
    row.querySelector(".title").textContent = title;
    row.querySelector(".blurb").textContent = h.addr;
    row.addEventListener("click", (e) => {
      if (e.target.classList.contains("del")) {
        saved.remove(h.addr);
        // The pairing goes with the row, so no key is left behind that would
        // let that computer back in with no PIN.
        pairing.forgetTarget(h.addr);
        // Syncing, forget it everywhere; otherwise this device only — the
        // hint under the list says which, so nobody is surprised by a machine
        // that comes back.
        void account.forget(h.addr);
        renderSaved();
        return;
      }
      if (e.target.classList.contains("ren")) {
        const next = prompt("Friendly name for this host (leave blank to reset to its device name):", cn);
        if (next !== null) {
          saved.setCustomName(h.addr, next);
          void account.remember({ ...h, customName: next.trim(), lastConnected: h.lastConnected || Date.now() });
          renderSaved();
        }
        return;
      }
      connect(h.addr, MODES[0]); // reconnect in Remote control
    });
    box.appendChild(row);
  }
  // Say which "forget" this is. Without an account the list is this device's
  // alone; with one, × removes the machine everywhere — and a device that
  // forgets something while signed out gets it back on the next sync, because
  // there are no tombstones (see account.js).
  const note = document.createElement("p");
  note.className = "saved-note";
  note.textContent = account.account() && account.syncEnabled()
    ? "Synced to your Universal ID — × forgets a machine on every device you sign in on."
    : "Kept on this device only. Sign in to sync them, or save them to a file.";
  box.appendChild(note);
  $("saved-export").hidden = list.length === 0;
}

// ---- session ---------------------------------------------------------------

async function connect(addr, mode, targetHost = null) {
  if (!addr) { status("Enter a bridge host:port first.", "err"); return; }
  await ready();
  activeMode = mode;
  activeAddr = targetHost ?? addr;

  document.body.classList.add("in-session");
  const attemptId = connBegin(targetHost ?? addr, () => { connHide(); disconnect(); });
  // The socket opening is what counts as connected; a close before that (or in
  // the moments after, which is how a wrong PIN ends) is a failed attempt.
  let opened = false;
  $("host-label").textContent = `Connecting to ${targetHost ?? addr}…`;
  $("btn-lock").hidden = !(mode.video && mode.input);
  $("video-hint").style.display = mode.video ? "none" : "flex";
  $("video-hint").textContent = mode.video ? "" : "Clicker mode — no video. Use your keyboard (arrows / Page Up·Down, F5, Esc).";
  $("log").innerHTML = "";

  const canvas = $("screen");
  renderer = new CanvasRenderer(canvas);
  decoder = new H264Decoder((frame) => renderer.draw(frame), (e) => log(`decoder error: ${e}`, "err"));
  transport = new Transport(addr, targetHost);
  input = new InputController(transport, renderer, canvas);

  transport.onOpen = () => {
    opened = true;
    // A Nearby target isn't saved: saved rows reconnect by treating their addr
    // as the bridge address, which a retargeted ip:port is not. Nearby hosts
    // reappear live from discovery instead.
    if (!targetHost) {
      saved.touch(addr, Date.now());
      void account.remember({ addr, lastConnected: Date.now() });
    }
    sendHelloAndAttach(mode);
    $("host-label").textContent = targetHost ?? addr;
    log(`connected — ${mode.label} (protocol v${protocol.protocol_version()})`, "ok");
    logEncryption(transport);
    showForget(transport);
    connSucceed(attemptId, `${mode.label} — ${targetHost ?? addr}`);
  };
  transport.onClose = () => {
    log("host disconnected", "dim");
    // Capture before `disconnect()` drops the transport.
    const t = transport;
    // Tear down either way; the overlay decides whether this was an attempt that
    // failed (say so, over the connect screen) or a session that ended (nothing
    // to report — the user asked for it, or the host went away).
    const failed = connBusy(attemptId);
    disconnect();
    if (failed) {
      connFail(
        attemptId,
        describeFailure(t?.failure, t?.lockedSeconds) ??
          // A handshake that started means the host was reached.
          (opened || t?.secure
            ? `${targetHost ?? addr} closed the connection — the PIN is the usual reason.`
            : `Couldn't reach ${targetHost ?? addr}.`),
        () => connect(addr, mode, targetHost),
      );
    }
  };
  transport.onError = (e) => log(`error: ${e?.message ?? e} (is the bridge running?)`, "err");
  transport.onMessage = onMessage;
  transport.connect(pinValue());
}

// Connect to a host across networks via the cloud rendezvous (M8). The remote
// host publishes a room code (its "Remote access" panel dials the same room as
// sender); the browser joins that code as receiver. The decode / render / input
// pipeline downstream is identical to the LAN path.
async function connectRoom(code, mode) {
  const room = code.trim().toUpperCase();
  if (!room) { status("Enter the code shown on the host first.", "err"); return; }
  await ready();
  activeMode = mode;
  activeAddr = `remote:${room}`;

  document.body.classList.add("in-session");
  const attemptId = connBegin(`Remote ${room}`, () => { connHide(); disconnect(); });
  let paired = false;
  $("host-label").textContent = `Remote ${room} — connecting…`;
  $("btn-lock").hidden = !(mode.video && mode.input);
  $("video-hint").style.display = mode.video ? "none" : "flex";
  $("video-hint").textContent = mode.video ? "" : "Clicker mode — no video. Use your keyboard (arrows / Page Up·Down, F5, Esc).";
  $("log").innerHTML = "";

  const canvas = $("screen");
  renderer = new CanvasRenderer(canvas);
  decoder = new H264Decoder((frame) => renderer.draw(frame), (e) => log(`decoder error: ${e}`, "err"));
  transport = new RoomTransport(ROOM_BASE, room, (bytes) => protocol.decode_message(bytes), {
    // Which handshake, from what the host announced — and what to remember.
    secure: (pin, hostHandshake) => openChannel(protocol, { hostHandshake, pin, target: `remote:${room}` }),
  });
  input = new InputController(transport, renderer, canvas);

  transport.onWaiting = () => {
    $("host-label").textContent = `Remote ${room} — waiting for the host…`;
    log("in the room — waiting for the host to come online", "dim");
    // Still connecting, but say what it is waiting for rather than spinning mute.
    if (connBusy(attemptId)) {
      connPaint("connecting", {
        title: "Connecting…",
        sub: `Remote ${room} — waiting for the host to come online`,
        actions: ["conn-cancel"],
      });
    }
  };
  transport.onPaired = () => {
    paired = true;
    sendHelloAndAttach(mode);
    $("host-label").textContent = `Remote ${room}`;
    log(`paired over the cloud relay — ${mode.label} (may be slower than LAN)`, "ok");
    logEncryption(transport);
    showForget(transport);
    connSucceed(attemptId, `${mode.label} — remote ${room}`);
  };
  transport.onPeerLeft = () => { log("host left the room", "dim"); disconnect(); };
  transport.onClose = () => {
    log("relay closed", "dim");
    const t = transport;
    const failed = connBusy(attemptId);
    disconnect();
    if (failed) {
      connFail(
        attemptId,
        describeFailure(t?.failure, t?.lockedSeconds) ??
          (paired ? `The remote host closed the connection.` : `Couldn't join room ${room}.`),
        () => connectRoom(room, mode),
      );
    }
  };
  transport.onError = (e) => log(`relay error: ${e?.message ?? e}`, "err");
  transport.onMessage = onMessage;
  transport.connect(pinValue());
}

/// The PIN as typed, as a number. One reader, because it now feeds two things
/// that MUST agree: the tunnel's key and the hello's `pin` field.
function pinValue() {
  return Number($("pin").value) || 0;
}

/// Say plainly whether this session is end-to-end encrypted.
///
/// ⚠️ Worth a line in the log because the answer depends on the machine at the
/// other end, not on this page: an older host relays in the clear, and the
/// relay — ours, on the cloud path — can read what passes through it. Claiming
/// encryption that isn't there would be worse than saying nothing.
function logEncryption(t) {
  const s = t.secure;
  if (s && s.kind !== "v1") {
    log("end-to-end encrypted — the relay cannot read this session", "ok");
    log(
      s.paired
        ? "paired with the PIN: this browser is now remembered, so next time it connects without one"
        : "reconnected as a paired device — no PIN needed",
      "ok",
    );
  } else if (s) {
    log("end-to-end encrypted — the relay cannot read this session", "ok");
    log(
      "but the host is an older build (v0.3): someone who records this connection could work out its PIN. Update the host.",
      "dim",
    );
  } else {
    log("not end-to-end encrypted: the host is an older build. Update it to encrypt.", "dim");
  }
}

/// "Forget this computer" is offered only for a host this browser is paired
/// with — the key a v2 handshake just proved, and one it still trusts.
function showForget(t) {
  $("btn-forget").hidden = !pairing.isTrustedHost(t?.secure?.hostKeyHex);
}

/// Drop the connected host's key and end the session: next time this browser
/// pairs with the PIN again. The host keeps its own record of this browser
/// until its Paired devices ▸ Forget is used.
function forgetThisComputer() {
  const hex = transport?.secure?.hostKeyHex;
  if (!pairing.isTrustedHost(hex)) return;
  if (!confirm("Forget this computer? This browser will ask for its PIN next time you connect.")) return;
  pairing.forgetHost(hex);
  disconnect();
  status("Forgotten — this browser will ask for that computer's PIN next time.", "ok");
}

// Send the ClientHello and start forwarding input — shared by the LAN and the
// cross-network room path (both expose the same `sendHello`/`send` surface).
function sendHelloAndAttach(mode) {
  const dpr = window.devicePixelRatio || 1;
  transport.sendHello(
    protocol,
    {
      width: Math.round(window.screen.width * dpr),
      height: Math.round(window.screen.height * dpr),
      captureMode: mode.capture,
      pin: pinValue(),
    },
  );
  input.setMode({ enabled: mode.input, pointerInput: mode.video && mode.input });
  input.attach();
  void awake.hold();
}

function onMessage(m) {
  switch (m.kind) {
    case "StreamStart":
      try {
        const codec = decoder.configureFromStreamStart(m);
        log(`stream ${m.width}×${m.height} ${m.codec} → decoder ready (${codec})`, "ok");
      } catch (e) { log(`cannot configure decoder: ${e}`, "err"); }
      break;
    case "Frame":
      decoder.decodeFrame(m);
      break;
    case "HostInfo":
      saved.label(activeAddr, m.name, m.os);
      $("host-label").textContent = m.name ? `${m.name} (${m.os})` : activeAddr;
      break;
    case "WindowList": log(`window list: ${m.window_count} window(s)`, "dim"); break;
    case "Snapshot": log(`snapshot slot ${m.slot}`, "dim"); break;
    default: break;
  }
}

function disconnect() {
  // A session that ends while its "Connected" tick is still up (the host went
  // away in that first second) has nothing left to confirm — drop the overlay.
  // A failure repaints it straight after, so this never eats a verdict.
  if (connPhase === "connected") connHide();
  input?.detach();
  decoder?.close();
  transport?.close();
  transport = decoder = renderer = input = null;
  void awake.release();
  $("btn-forget").hidden = true;
  if (document.fullscreenElement) document.exitFullscreen?.();
  document.body.classList.remove("in-session");
  renderSaved();
}

// ---- decode self-test (host-independent; see M7c) --------------------------

function parseAvcc(d) {
  let o = 5;
  const numSps = d[o++] & 0x1f;
  let sps;
  for (let i = 0; i < numSps; i++) { const len = (d[o] << 8) | d[o + 1]; o += 2; if (i === 0) sps = d.slice(o, o + len); o += len; }
  const numPps = d[o++];
  let pps;
  for (let i = 0; i < numPps; i++) { const len = (d[o] << 8) | d[o + 1]; o += 2; if (i === 0) pps = d.slice(o, o + len); o += len; }
  return { sps, pps };
}

export async function runDecodePipelineSelfTest() {
  await ready();
  if (!("VideoEncoder" in window) || !("VideoDecoder" in window)) {
    return { ok: false, reason: "WebCodecs unavailable in this browser" };
  }
  const W = 320, H = 240;
  const src = new OffscreenCanvas(W, H);
  const c = src.getContext("2d");
  c.fillStyle = "#0a84ff"; c.fillRect(0, 0, W, H);
  c.fillStyle = "#fff"; c.font = "28px sans-serif"; c.fillText("decode OK", 70, 130);

  let description = null;
  const chunks = [];
  const enc = new VideoEncoder({
    output: (chunk, meta) => { if (meta?.decoderConfig?.description) description = new Uint8Array(meta.decoderConfig.description); chunks.push(chunk); },
    error: (e) => { throw e; },
  });
  enc.configure({ codec: "avc1.42001f", width: W, height: H, avc: { format: "avc" } });
  const srcFrame = new VideoFrame(src, { timestamp: 0 });
  enc.encode(srcFrame, { keyFrame: true });
  srcFrame.close();
  await enc.flush();
  enc.close();
  if (!description || chunks.length === 0) return { ok: false, reason: "encoder produced no avcC config" };

  const { sps, pps } = parseAvcc(description);
  const codec = protocol.avc_codec_string(sps);
  const rebuilt = protocol.avcc_description(sps, pps);
  const decoded = await new Promise((resolve, reject) => {
    const out = [];
    const dec = new VideoDecoder({ output: (f) => out.push(f), error: reject });
    dec.configure({ codec, description: rebuilt, optimizeForLatency: true });
    const buf = new Uint8Array(chunks[0].byteLength);
    chunks[0].copyTo(buf);
    dec.decode(new EncodedVideoChunk({ type: "key", timestamp: 0, data: buf }));
    dec.flush().then(() => resolve(out)).catch(reject);
  });
  if (decoded.length === 0) return { ok: false, reason: "decoder produced no frame" };
  const f = decoded[0];
  const result = { ok: f.displayWidth === W && f.displayHeight === H, codec, frameSize: [f.displayWidth, f.displayHeight] };
  f.close();
  return result;
}

// ---- boot ------------------------------------------------------------------

/**
 * The Universal ID control in the bar, and the dialog behind it.
 *
 * Signing in is optional and changes nothing about connecting; what it buys is
 * the saved-machine list following the account, opt-in. Everything
 * here fails quietly — this client is routinely used on a LAN with no way out.
 */
function wireAccount() {
  const back = $("account-backdrop");
  const label = $("account-label");
  const msg = $("account-msg");
  const emailField = $("account-email-field");
  const codeField = $("account-code-field");
  const submit = $("account-submit");
  const backBtn = $("account-back");
  // "Sync saved computers to my account" — unticked until the person ticks it.
  const syncBox = $("account-sync");
  let stage = "email";

  const say = (text, bad = false) => {
    msg.textContent = text ?? "";
    msg.hidden = !text;
    msg.classList.toggle("bad", !!bad);
  };

  function paint() {
    const who = account.account();
    label.textContent = who ? (who.email || "Signed in") : "Sign in";
    $("account-signed-in").hidden = !who;
    $("account-signed-out").hidden = !!who;
    $("account-title").textContent = who ? "Your Universal ID" : "Sign in";
    $("account-intro").textContent = who
      ? `Signed in as ${who.email}.`
      : "Sign in with your Universal ID, the same account as every other UNI·SIM app. Connecting never needs an account.";
    syncBox.checked = !!who && account.syncEnabled();
    void paintTwoStep();
  }

  // Signed in to an account with an authenticator app but without its code:
  // ask for it, and keep sync switched off until it is in.
  const twoStepBox = $("account-twostep");
  async function paintTwoStep() {
    const due = !!account.account() && (await account.twoStepState()) === "due";
    twoStepBox.hidden = !due;
    syncBox.disabled = due;
    return due;
  }

  function toEmailStage() {
    stage = "email";
    codeField.hidden = true;
    emailField.hidden = false;
    backBtn.hidden = true;
    submit.textContent = "Email me a code";
    say(null);
  }

  const open = () => { back.classList.add("open"); paint(); };
  const close = () => { back.classList.remove("open"); toEmailStage(); };

  $("account-btn").addEventListener("click", open);
  $("account-close").addEventListener("click", close);
  back.addEventListener("click", (e) => { if (e.target === back) close(); });
  backBtn.addEventListener("click", toEmailStage);

  submit.addEventListener("click", async () => {
    const email = $("account-email").value.trim();
    submit.disabled = true;
    try {
      if (stage === "email") {
        if (!email.includes("@")) { say("Enter your email address.", true); return; }
        await account.sendCode(email);
        stage = "code";
        emailField.hidden = true;
        codeField.hidden = false;
        backBtn.hidden = false;
        submit.textContent = "Sign in";
        say(`We emailed a 6-digit code to ${email}.`);
        $("account-code").focus();
      } else {
        await account.verifyCode(email, $("account-code").value);
        say(null);
        if (await paintTwoStep()) {
          say("This account uses an authenticator app. Enter its code to finish signing in.");
          $("account-totp").focus();
          return;
        }
        close();
        await syncSaved();
      }
    } catch (err) {
      say(String(err.message ?? err), true);
    } finally {
      submit.disabled = false;
    }
  });

  $("account-totp-submit").addEventListener("click", async () => {
    const btn = $("account-totp-submit");
    btn.disabled = true;
    try {
      await account.enterTwoStepCode($("account-totp").value);
      $("account-totp").value = "";
      await paintTwoStep();
      say(account.syncEnabled() ? "Code accepted. Your saved computers are syncing." : "Code accepted.");
      // The list the account holds, now that it is readable — no reload.
      await syncSaved();
    } catch (err) {
      say(String(err.message ?? err), true);
    } finally {
      btn.disabled = false;
    }
  });

  syncBox.addEventListener("change", async () => {
    syncBox.disabled = true;
    try {
      if (syncBox.checked) {
        const { merged } = await account.setSyncEnabled(true, saved.load());
        if (merged) saved.replaceAll(merged);
        say(merged ? "Your saved computers now sync to this account." : "Sync is on. It will catch up when this device can reach the internet.");
      } else {
        const { deleted } = await account.setSyncEnabled(false);
        say(deleted
          ? "Sync is off. Your saved computers were removed from your account and stay on this device."
          : "Sync is off. They will be removed from your account the next time this device can reach the internet.");
      }
      renderSaved();
    } finally {
      syncBox.disabled = false;
    }
  });

  $("account-signout").addEventListener("click", async () => {
    await account.signOut();
    close();
  });

  account.onAccountChange(paint);
  paint();
}

/**
 * Saved computers as a file — "Save saved computers to a file" and "Open a file
 * of saved computers" under the saved list: the way to move them with no
 * account (signing in and syncing is the other). The file is the suite's
 * transfer envelope (savedFile.js); the Android app reads and writes the same
 * one. An opened file is merged in, then — signed in with sync on — merged
 * with the account too, so the new computers reach the other devices.
 */
function wireSavedFile() {
  const msg = $("saved-file-msg");
  const say = (text, bad = false) => {
    msg.textContent = text ?? "";
    msg.hidden = !text;
    msg.classList.toggle("bad", !!bad);
  };

  $("saved-export").addEventListener("click", () => {
    const list = saved.load();
    if (!list.length) return;
    const { text, fileName } = savedFile.packSavedMachines(list);
    const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
    say(`Saved ${list.length === 1 ? "1 computer" : `${list.length} computers`} to ${fileName}. PINs are never in the file.`);
  });

  const picker = $("saved-import-file");
  picker.accept = savedFile.ACCEPT;
  $("saved-import").addEventListener("click", () => picker.click());
  picker.addEventListener("change", async () => {
    const file = picker.files?.[0];
    picker.value = ""; // the same file can be picked again
    if (!file) return;
    if (file.size > savedFile.MAX_BYTES) { say(savedFile.ERRORS["too-big"], true); return; }
    let text;
    try { text = await file.text(); } catch { say(savedFile.ERRORS.damaged, true); return; }
    const r = savedFile.readSavedMachines(text);
    if (!r.ok) { say(r.message, true); return; }
    const { list, added, updated } = savedFile.mergeSavedMachines(saved.load(), r.machines);
    saved.replaceAll(list);
    renderSaved();
    const parts = [];
    parts.push(added === 1 ? "Added 1 computer" : `Added ${added} computers`);
    if (updated) parts.push(updated === 1 ? "updated 1" : `updated ${updated}`);
    let line = parts.join(", ") + ".";
    if (!added && !updated) line = "You already had every computer in that file.";
    if (r.skipped) line += ` ${r.skipped === 1 ? "1 entry was" : `${r.skipped} entries were`} not readable and left out.`;
    say(line);
    // Open the list so what was added is in view.
    const l = $("saved-list");
    if (l.hidden) $("saved-toggle").click();
    // Signed in with sync on, the account gets them too (no-op otherwise).
    if (added || updated) void syncSaved();
  });
}

/** Merge this device's saved machines with the account's, then repaint. */
async function syncSaved() {
  const merged = await account.syncSaved(saved.load());
  if (!merged) return;              // signed out, or no route out — keep what we have
  saved.replaceAll(merged);
  renderSaved();
}

export function boot() {
  renderModes();
  wireAccount();
  if (HOSTED) {
    // Remote only — see HOSTED. Saved connections are LAN addresses, so they
    // stay hidden too (renderSaved is what would un-hide them).
    document.body.classList.add("hosted");
    $("lan-section").hidden = true;
    $("room-connect").before($("pin-field"));
  } else {
    wireSavedFile();
    $("saved-file").hidden = false;
    renderSaved();
    void syncSaved();
    startNearbyPolling();
  }
  // A changed bridge address means a different /peers source — refresh now.
  $("addr").addEventListener("change", () => { lastNearbyJson = ""; pollNearby(); });

  $("saved-toggle").addEventListener("click", () => {
    const t = $("saved-toggle"), l = $("saved-list");
    const open = l.hidden;
    l.hidden = !open;
    t.classList.toggle("open", open);
    t.setAttribute("aria-expanded", String(open));
  });

  // Advanced ▸ About this app. Every other app in the suite got this on
  // 2026-08-29 through the SDK; this client cannot use that component (React),
  // so the same category and the same content are built here — see index.html.
  $("advanced-toggle").addEventListener("click", () => {
    const t = $("advanced-toggle"), l = $("advanced-list");
    const open = l.hidden;
    l.hidden = !open;
    t.classList.toggle("open", open);
    t.setAttribute("aria-expanded", String(open));
  });
  // Advanced ▸ Appearance. The choice, its storage and the `.dark` class all
  // live in the inline script at the top of index.html — it has to run before
  // the first paint — so this only reflects the current choice and changes it.
  const appearance = window.screensAppearance;
  for (const radio of document.querySelectorAll('input[name="appearance"]')) {
    radio.checked = (appearance?.get() ?? "light") === radio.value;
    radio.addEventListener("change", () => { if (radio.checked) appearance?.set(radio.value); });
  }
  const about = $("about-backdrop");
  const closeAbout = () => about.classList.remove("open");
  $("about-open").addEventListener("click", () => about.classList.add("open"));
  $("about-close").addEventListener("click", closeAbout);
  // Click-outside and Escape, the two ways every dialog in the suite closes.
  // The listener is on the backdrop and checks the target, so a click INSIDE
  // the card doesn't dismiss the thing you opened to read.
  about.addEventListener("click", (e) => { if (e.target === about) closeAbout(); });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && about.classList.contains("open")) closeAbout();
  });
  // Remote (across networks): connect by the host's room code, in Remote control.
  const roomConnect = () => connectRoom($("room-code").value, MODES[0]);
  $("room-connect").addEventListener("click", roomConnect);
  $("room-code").addEventListener("keydown", (e) => { if (e.key === "Enter") roomConnect(); });
  // A shared link (?remote=CODE or #remote=CODE) prefills the code.
  const remoteParam = new URLSearchParams(location.search).get("remote")
    ?? new URLSearchParams(location.hash.slice(1)).get("remote");
  if (remoteParam) $("room-code").value = remoteParam.toUpperCase();

  // The connection overlay's three buttons. Cancel/Retry act on whatever the
  // live attempt registered; "Back to home" just uncovers the connect screen,
  // which a failed attempt has already been torn down to.
  $("conn-cancel").addEventListener("click", () => onConnCancel?.());
  $("conn-retry").addEventListener("click", () => { connHide(); onConnRetry?.(); });
  $("conn-home").addEventListener("click", connHide);

  $("btn-disconnect").addEventListener("click", disconnect);
  $("btn-forget").addEventListener("click", forgetThisComputer);
  $("btn-fullscreen").addEventListener("click", () => {
    if (document.fullscreenElement) document.exitFullscreen?.();
    else $("session-view").requestFullscreen?.();
  });
  $("btn-lock").addEventListener("click", () => input?.lockPointer());
  $("selftest").addEventListener("click", async () => {
    status("running decode self-test…");
    try {
      const r = await runDecodePipelineSelfTest();
      status(r.ok ? `self-test passed — decoded ${r.frameSize.join("×")} via ${r.codec}` : `self-test failed — ${r.reason}`, r.ok ? "ok" : "err");
    } catch (e) { status(`self-test error: ${e?.message ?? e}`, "err"); }
  });

  ready()
    .then(() => status(HOSTED
      ? `Ready (protocol v${protocol.protocol_version()}). Enter the code from the host's Remote access panel, and its PIN.`
      : `Ready (protocol v${protocol.protocol_version()}). Start the bridge, then pick a mode.`))
    .catch((e) => status(`WASM init failed: ${e}`, "err"));

  window.runDecodePipelineSelfTest = runDecodePipelineSelfTest;
}
