// RX-UI: the working signal, a near copy of photoRx's.
// The working signal: one sign, for the whole app, that glitchRx is busy
// with something you are waiting for (opening a photo, a raw developing,
// a render after a slider). Copied from photoRx 0.14.0 (its D-80,
// `web/src/lib/work.svelte.ts`), unchanged but for this note. Two rules
// keep it calm: nothing shows for the first 200 ms, so quick work never
// flickers, and once shown it stays at least 400 ms, so it never blinks.
// Work that holds up the page itself says so (`begin(true)`): the line must
// be there before it starts, as nothing can be shown while it runs.
//
// Wrap the wait: `await working(preview(...))`. Any number may overlap;
// the signal shows while at least one is under way.

/** How long work may run before the signal shows. */
export const DELAY_MS = 200;
/** The least time the signal stays once shown. */
export const HOLD_MS = 400;

/** The timing rules on their own, with the clock passed in, for tests. */
export class Signal {
  /** Whether the signal is showing. */
  shown = $state(false);
  private count = 0;
  private shownAt = 0;
  private showTimer: ReturnType<typeof setTimeout> | null = null;
  private hideTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(private now: () => number = () => performance.now()) {}

  /** Work started; call the function it returns when it ends. `atOnce`: shown
   *  without the delay. */
  begin(atOnce = false): () => void {
    this.count++;
    if (this.hideTimer) {
      clearTimeout(this.hideTimer);
      this.hideTimer = null;
    }
    if (atOnce && !this.shown) this.show();
    if (!this.shown && !this.showTimer) this.showTimer = setTimeout(() => this.show(), DELAY_MS);
    let ended = false;
    return () => {
      if (ended) return;
      ended = true;
      this.end();
    };
  }

  private show() {
    if (this.showTimer) clearTimeout(this.showTimer);
    this.showTimer = null;
    this.shown = true;
    this.shownAt = this.now();
  }

  private end() {
    if (--this.count > 0) return;
    if (this.showTimer) {
      // Done before it showed: nothing to see.
      clearTimeout(this.showTimer);
      this.showTimer = null;
      return;
    }
    const left = Math.max(0, HOLD_MS - (this.now() - this.shownAt));
    this.hideTimer = setTimeout(() => {
      this.hideTimer = null;
      this.shown = false;
    }, left);
  }
}

/** The app's one working signal. */
export const work = new Signal();

/** Show the working signal while `p` is under way; resolves as `p` does. */
export function working<T>(p: Promise<T>): Promise<T> {
  const done = work.begin();
  return p.finally(done);
}
