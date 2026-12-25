// The browser client's screen wake lock. Run: node --test apps/web/awake.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { Awake } from "./src/awake.js";

function browser() {
  const locks = [];
  const doc = new EventTarget();
  doc.visibilityState = "visible";
  const nav = {
    wakeLock: {
      async request(type) {
        assert.equal(type, "screen");
        const lock = { released: false, async release() { this.released = true; } };
        locks.push(lock);
        return lock;
      },
    },
  };
  const held = () => locks.filter((l) => !l.released).length;
  const show = (state) => {
    doc.visibilityState = state;
    // The browser itself lets go of a hidden tab's locks.
    if (state === "hidden") for (const l of locks) l.released = true;
    doc.dispatchEvent(new Event("visibilitychange"));
    return new Promise((r) => setTimeout(r));
  };
  return { nav, doc, locks, held, show };
}

test("held for a session, and let go when it ends", async () => {
  const b = browser();
  const awake = new Awake(b.nav, b.doc);
  assert.equal(b.held(), 0);
  await awake.hold();
  await awake.hold();
  assert.equal(b.locks.length, 1, "asked for once");
  await awake.release();
  assert.equal(b.held(), 0);
  await b.show("visible");
  assert.equal(b.held(), 0, "not taken again after the session");
});

test("taken again when the tab comes back", async () => {
  const b = browser();
  const awake = new Awake(b.nav, b.doc);
  await awake.hold();
  await b.show("hidden");
  assert.equal(b.held(), 0);
  await b.show("visible");
  assert.equal(b.held(), 1);
});

test("a session that ends while the browser is still answering keeps no lock", async () => {
  const b = browser();
  const awake = new Awake(b.nav, b.doc);
  const asking = awake.hold();
  await awake.release();
  await asking;
  assert.equal(b.held(), 0);
});

test("a browser without it, or that refuses, is left alone", async () => {
  const { doc } = browser();
  await new Awake({}, doc).hold();
  await new Awake({ wakeLock: { request: async () => { throw new Error("NotAllowedError"); } } }, doc).hold();
});
