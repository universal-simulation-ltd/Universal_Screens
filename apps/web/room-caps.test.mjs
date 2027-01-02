// The browser half of the room's encryption negotiation.
//
// `crates/web-bridge` proves the *host* announces `{"type":"caps","e2ee":true}`
// on pairing. This proves what the tab does with that — and, more importantly,
// what it does when the announcement never comes, which is the case that keeps
// every already-installed host working.
//
// ⚠️ No server and no WASM: `globalThis.WebSocket` is stubbed and the secure
// channel is a spy. A real room needs the portal Worker (`room.test.mjs`) and a
// real tunnel needs the bridge (`secure.test.mjs`); this covers the decision
// logic between them, which neither of those can reach deterministically — you
// cannot ask a real host to be an old one.
//
// Run: node apps/web/room-caps.test.mjs

let failures = 0;
const A = (cond, msg) => {
  console.log((cond ? "PASS" : "FAIL") + ": " + msg);
  if (!cond) failures++;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// --- a WebSocket stand-in the test drives by hand ----------------------------
class FakeSocket {
  static last = null;
  constructor(url) {
    this.url = url;
    this.readyState = 1; // OPEN
    this.sent = [];
    this.binaryType = "";
    FakeSocket.last = this;
    queueMicrotask(() => this.onopen?.());
  }
  send(data) {
    this.sent.push(data);
  }
  close() {
    this.readyState = 3;
    this.onclose?.();
  }
  /// Deliver a rendezvous signal (text) from the room.
  signal(obj) {
    this.onmessage?.({ data: JSON.stringify(obj) });
  }
  /// Deliver binary from the peer.
  binary(bytes) {
    this.onmessage?.({ data: bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) });
  }
}
globalThis.WebSocket = FakeSocket;
globalThis.WebSocket.OPEN = 1;

const { RoomTransport } = await import("./src/room.js");

/// A SecureChannel stand-in: opens as soon as it is handed anything. Like the
/// real factory (`openChannel`), it builds nothing for a host that announced
/// nothing (hostHandshake 0).
function fakeSecure(pin, hostHandshake) {
  if (!hostHandshake) return null;
  return {
    pin,
    hostHandshake,
    opened: false,
    firstMessage: new Uint8Array([0x55, 0x53, 0x43, 0x52, 0x01, 0xaa]),
    get open() {
      return this.opened;
    },
    receive(_bytes) {
      this.opened = true;
      return [];
    },
    seal(body) {
      // Something recognisably not the plaintext.
      return new Uint8Array([0xff, ...body]);
    },
  };
}

// --- 1. host announces caps -> the tab encrypts ------------------------------
{
  let made = null;
  const rt = new RoomTransport("ws://room.invalid", "ABCD", (b) => b, {
    secure: (pin, hs) => (made = fakeSecure(pin, hs)),
    capsWaitMs: 500,
  });
  let paired = false;
  rt.onPaired = () => { paired = true; };
  rt.connect(4321);
  await sleep(5);

  const ws = FakeSocket.last;
  ws.signal({ type: "caps", e2ee: true });
  ws.signal({ type: "paired", peerRole: "sender" });
  await sleep(30);

  A(made !== null, "a host that announces caps gets an encrypted tunnel");
  A(made?.pin === 4321, "the tunnel is keyed with the PIN passed to connect()");
  A(made?.hostHandshake === 1, "a caps signal without `handshake` is a v0.3 host (v1 tunnel)");
  A(ws.sent.length === 1 && ws.sent[0][0] === 0x55, "the handshake goes out first, preamble and all");
  A(!paired, "onPaired is withheld until the tunnel is open — nothing may be sent before it");

  ws.binary(new Uint8Array([1, 2, 3])); // the host's handshake reply
  await sleep(30);
  A(paired, "once the tunnel opens, onPaired fires and the hello can go");
  A(rt.encrypted === true, "and the session reports itself as encrypted");

  rt.send(new Uint8Array([7, 7]));
  A(ws.sent.at(-1)[0] === 0xff, "what it sends afterwards is sealed, not plaintext");
}

// --- 2. an older host announces nothing -> plaintext, and it still works ------
{
  let made = null;
  const rt = new RoomTransport("ws://room.invalid", "ABCD", (b) => b, {
    secure: (pin, hs) => (made = fakeSecure(pin, hs)),
    capsWaitMs: 120, // the real 1.5s, shortened so the test is quick
  });
  let paired = false;
  rt.onPaired = () => { paired = true; };
  rt.connect(4321);
  await sleep(5);

  const ws = FakeSocket.last;
  ws.signal({ type: "paired", peerRole: "sender" });
  A(!paired, "the tab waits before deciding — it cannot know yet");

  await sleep(250); // longer than capsWaitMs
  A(made === null, "no announcement means no tunnel");
  A(paired, "but the session still pairs, so an older host keeps working");
  A(rt.encrypted === false, "and it reports itself as NOT encrypted rather than implying otherwise");

  rt.send(new Uint8Array([7, 7]));
  A(ws.sent.at(-1)[0] === 7, "what it sends is the plaintext body, as before");
}

// --- 3. no secure factory at all (the plaintext room test's shape) -----------
{
  const rt = new RoomTransport("ws://room.invalid", "ABCD", (b) => b);
  let paired = false;
  rt.onPaired = () => { paired = true; };
  rt.connect();
  await sleep(5);
  FakeSocket.last.signal({ type: "caps", e2ee: true });
  FakeSocket.last.signal({ type: "paired", peerRole: "sender" });
  await sleep(20);
  A(paired, "with no secure factory the tab pairs immediately, caps or not");
  A(rt.encrypted === false, "and stays plaintext — the caller opted out");
}

// --- 4. a current host announces the v2 handshake ----------------------------
{
  let seen = null;
  const rt = new RoomTransport("ws://room.invalid", "ABCD", (b) => b, {
    secure: (pin, hs) => { seen = hs; return fakeSecure(pin, hs); },
    capsWaitMs: 500,
  });
  rt.connect(4321);
  await sleep(5);
  const ws = FakeSocket.last;
  ws.signal({ type: "caps", e2ee: true, handshake: 2 });
  ws.signal({ type: "paired", peerRole: "sender" });
  await sleep(30);
  A(seen === 2, "`handshake: 2` reaches the factory, so the tab pairs with SPAKE2");
}

// --- 5. the factory refuses a downgrade -> the attempt ends, and says why -----
{
  let paired = false;
  let closed = false;
  const rt = new RoomTransport("ws://room.invalid", "ABCD", (b) => b, {
    secure: () => "refuse",
    capsWaitMs: 500,
  });
  rt.onPaired = () => { paired = true; };
  rt.onClose = () => { closed = true; };
  rt.connect(4321);
  await sleep(5);
  const ws = FakeSocket.last;
  ws.signal({ type: "caps", e2ee: true });
  ws.signal({ type: "paired", peerRole: "sender" });
  await sleep(30);
  A(!paired && closed, "a refused downgrade never pairs and closes the room");
  A(rt.failure === "downgrade", "and reports the downgrade");
  A(ws.sent.length === 0, "nothing at all was sent — not even a v1 handshake");
}

// --- 6. the decision itself (pairing.plan) -------------------------------------
{
  globalThis.localStorage = undefined; // pairing.js must survive no storage
  const { plan, trustedHosts, isPinnedV2 } = await import("./src/pairing.js");
  A(trustedHosts().length === 0 && !isPinnedV2("x"), "no storage reads as nothing remembered, not a crash");
  const p = (o) => plan({ hostHandshake: 2, pin: 0, trusted: [], pinned: false, ...o });
  A(p({ pin: 1234 }) === "pair", "a typed PIN pairs with a current host");
  A(p({ trusted: ["k"] }) === "known", "no PIN and a remembered host: reconnect by key");
  A(p({}) === "pair", "no PIN and nothing remembered: pair over 0 (a host with pairing off)");
  A(p({ hostHandshake: 1 }) === "v1", "a v0.3 host gets the v1 tunnel — the best it can do");
  A(p({ hostHandshake: 0 }) === "plain", "an older host still: plaintext, as before");
  A(p({ hostHandshake: 1, pinned: true }) === "refuse", "but never for a host that spoke v2 to this tab");
  A(p({ hostHandshake: 0, pinned: true }) === "refuse", "nor plaintext for one");
}

// --- 7. "Forget this computer" (pairing.forgetHost) ----------------------------
{
  const mem = new Map();
  globalThis.localStorage = {
    getItem: (k) => (mem.has(k) ? mem.get(k) : null),
    setItem: (k, v) => mem.set(k, String(v)),
  };
  const { rememberHost, forgetHost, isTrustedHost, trustedHosts, markV2, isPinnedV2 } = await import("./src/pairing.js");
  const a = "a".repeat(64), b = "b".repeat(64);
  rememberHost(a);
  rememberHost(b);
  markV2("remote:ABC123");
  forgetHost(a);
  A(!isTrustedHost(a) && isTrustedHost(b), "forgets that computer only; the others stay paired");
  A(trustedHosts().length === 1, "and leaves exactly the one");
  A(isPinnedV2("remote:ABC123"), "keeps the v2 pin, so a forgotten host still can't be downgraded");
  forgetHost("not-a-key");
  A(isTrustedHost(b), "an unknown key changes nothing");
  globalThis.localStorage = undefined;
}

// --- 8. Deleting a saved row forgets its pairing (pairing.forgetTarget) -------
{
  const mem = new Map();
  globalThis.localStorage = {
    getItem: (k) => (mem.has(k) ? mem.get(k) : null),
    setItem: (k, v) => mem.set(k, String(v)),
  };
  const { rememberHost, noteHostAt, hostKeyAt, forgetTarget, isTrustedHost } = await import("./src/pairing.js?delete");
  const a = "a".repeat(64), b = "b".repeat(64);
  rememberHost(a);
  rememberHost(b);
  noteHostAt("192.168.1.20:9002", a);
  noteHostAt("192.168.1.30:9002", b);
  noteHostAt("192.168.1.40:9002", "not-a-key");
  A(hostKeyAt("192.168.1.20:9002") === a, "remembers which key answered at an address");
  A(hostKeyAt("192.168.1.40:9002") === null, "ignores a malformed key");
  A(hostKeyAt("__proto__") === null, "no inherited property reads as a key");
  A(forgetTarget("192.168.1.20:9002") === true, "deleting that row forgets its pairing");
  A(!isTrustedHost(a) && isTrustedHost(b), "and only that one");
  A(hostKeyAt("192.168.1.20:9002") === null, "the note goes too");
  A(forgetTarget("192.168.1.99:9002") === false, "a row never paired forgets nothing");
  A(isTrustedHost(b), "and leaves the others alone");

  // Pairings from before addresses were noted: `hosts` and `v2`, no `at`.
  const KEY = "universal-screens.pairing";
  const older = (v) => mem.set(KEY, JSON.stringify(v));
  const [t1, t2] = ["192.168.1.20:9002", "192.168.1.30:9002"];
  older({ hosts: [a], v2: [t1] });
  A(forgetTarget(t1) === true && !isTrustedHost(a), "an older pairing with only one possible address is forgotten");
  older({ hosts: [a, b], v2: [t1, t2], at: { [t2]: b } });
  A(forgetTarget(t1) === true && !isTrustedHost(a) && isTrustedHost(b), "also when every other one is noted");
  older({ hosts: [a, b], v2: [t1, t2] });
  A(forgetTarget(t1) === false && isTrustedHost(a) && isTrustedHost(b), "two older pairings: no guess");
  older({ hosts: [a], v2: [t1, "remote:ABC234"] });
  A(forgetTarget(t1) === false && isTrustedHost(a), "one that may have been made over Remote access: no guess");
  older({ hosts: [a], v2: [t2] });
  A(forgetTarget(t1) === false && isTrustedHost(a), "a row that never paired forgets nothing");
  globalThis.localStorage = undefined;
}

console.log(failures ? `\n${failures} check(s) failed` : "\nall checks passed");
process.exitCode = failures ? 1 : 0;
