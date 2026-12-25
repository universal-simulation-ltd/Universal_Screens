// Hold off the device's screen timeout while a session is open: somebody
// watching or presenting can go many minutes without touching it. The phone
// apps do the same.
//
// A browser lets go of the lock whenever the tab is hidden, so it is asked for
// again when the tab comes back. One that has no wake lock, or refuses (low
// battery, a page not served over https), just sleeps as it always did.

export class Awake {
  /** `nav` and `doc` are the browser's own; a test passes stand-ins. */
  constructor(nav = globalThis.navigator, doc = globalThis.document) {
    this.nav = nav;
    this.doc = doc;
    this.wanted = false;
    this.lock = null;
    doc?.addEventListener("visibilitychange", () => void this.#ask());
  }

  hold() {
    this.wanted = true;
    return this.#ask();
  }

  release() {
    this.wanted = false;
    const lock = this.lock;
    this.lock = null;
    return lock?.release().catch(() => {});
  }

  async #ask() {
    if (!this.wanted || this.doc?.visibilityState !== "visible") return;
    if (this.lock && !this.lock.released) return;
    try {
      const lock = await this.nav?.wakeLock?.request("screen");
      if (!lock) return;
      // The session may have ended, or another request won, while this waited.
      if (this.wanted && !(this.lock && !this.lock.released)) this.lock = lock;
      else await lock.release();
    } catch {
      // Refused: nothing to tell anyone, the screen behaves as usual.
    }
  }
}
