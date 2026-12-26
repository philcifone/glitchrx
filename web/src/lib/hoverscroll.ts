// RX-UI: a row that a mouse moves by hovering, copied from photoRx's.
//
// A row that scrolls sideways moves under a finger or a trackpad, but a plain
// mouse has no way to reach what is past its ends. So near an end the row
// moves by itself, faster the nearer the mouse is to the edge, and stops at the
// middle, where every button holds still to be clicked. A mouse's wheel
// moves it too.

/** How far in from an end the row starts to move, in px; at most a third of it. */
const ZONE = 56;
/** The fastest it goes, at the very edge, in px a second. */
const FASTEST = 520;

/** How fast a row `width` wide moves with the mouse `x` in from its left:
 *  px a second, below 0 to show more of its left. */
export function hoverSpeed(x: number, width: number): number {
  const zone = Math.min(ZONE, width / 3);
  const near = (d: number) => Math.min(1, Math.max(0, 1 - d / zone));
  const v = near(width - x) - near(x);
  // Squared: slow to start, so a mouse just passing hardly moves it.
  return Math.sign(v) * v * v * FASTEST;
}

/** An attachment: the row moves under a mouse near its ends, or by its wheel. */
export function hoverScroll(row: HTMLElement): () => void {
  let x: number | null = null;
  let frame = 0;
  let last = 0;
  /** What is left over of a pixel: a browser may round scrollLeft. */
  let rest = 0;

  function step(now: number) {
    frame = 0;
    if (x === null) return;
    const r = row.getBoundingClientRect();
    const v = hoverSpeed(x - r.left, r.width);
    const by = v * Math.min(0.05, (now - last) / 1000) + rest;
    last = now;
    const whole = Math.trunc(by);
    rest = v ? by - whole : 0;
    if (whole) row.scrollLeft += whole;
    if (v) frame = requestAnimationFrame(step);
  }
  function move(e: PointerEvent) {
    if (e.pointerType !== 'mouse') return;
    x = e.clientX;
    if (frame) return;
    last = performance.now();
    frame = requestAnimationFrame(step);
  }
  function leave() {
    x = null;
  }
  function wheel(e: WheelEvent) {
    // A trackpad's own sideways scroll already works.
    if (Math.abs(e.deltaX) >= Math.abs(e.deltaY) || row.scrollWidth <= row.clientWidth) return;
    e.preventDefault();
    // Down goes on through the row, whichever way it runs.
    const on = getComputedStyle(row).flexDirection === 'row-reverse' ? -1 : 1;
    row.scrollLeft += on * (e.deltaMode === WheelEvent.DOM_DELTA_LINE ? e.deltaY * 24 : e.deltaY);
  }
  row.addEventListener('pointermove', move);
  row.addEventListener('pointerleave', leave);
  row.addEventListener('wheel', wheel, { passive: false });
  return () => {
    cancelAnimationFrame(frame);
    row.removeEventListener('pointermove', move);
    row.removeEventListener('pointerleave', leave);
    row.removeEventListener('wheel', wheel);
  };
}
