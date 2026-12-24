// RX-UI: a deleted step's animation, the same in photoRx.
// Deleting a step shows it leave: the card slides off to the left, and the
// others move from where they were to where they now are.
// Two steps alike look the same after a delete, so without it nothing seems
// to have happened.
//
// "Where they now are" is measured, not guessed: cards below come up; with
// the list scrolled to its end the ones above come down instead, since the
// list got shorter; and in a short list, losing its last card, none moves.

import { tick } from 'svelte';

const AWAY_MS = 340;
const MOVE_MS = 320;
/** The others wait this long, so the card is seen to go first. */
const MOVE_AFTER_MS = 120;
const EASE = 'cubic-bezier(0.2, 0.7, 0.3, 1)';

/** How far each of a list's items moved, less what its own parent item did
 *  (a card in a group rides along with the group). */
export function moves<T>(items: T[], parent: (t: T) => T | null, was: Map<T, number>, now: Map<T, number>): Map<T, number> {
  const by = (t: T) => (was.get(t) ?? 0) - (now.get(t) ?? 0);
  const out = new Map<T, number>();
  for (const t of items) {
    const p = parent(t);
    const d = by(t) - (p ? by(p) : 0);
    if (Math.abs(d) >= 1) out.set(t, d);
  }
  return out;
}

/**
 * Remove `cards` (list items inside `well`, the part that scrolls) by calling
 * `remove`, showing it. `others: false` leaves the rest to the list's own
 * animation (Edit mode's).
 */
export async function slideAway(cards: HTMLElement[], well: HTMLElement | null, remove: () => void, others = true): Promise<void> {
  if (!well || !cards.length || matchMedia('(prefers-reduced-motion: reduce)').matches) return remove();
  const top = (el: Element) => el.getBoundingClientRect().top;
  const items = () => [...well.querySelectorAll<HTMLElement>('ol > li')];
  const was = new Map(items().map((el) => [el, top(el)]));

  // Copies of the cards leave, over the list and cut off where it is: the
  // cards themselves are gone at once, so a quick undo or a second delete
  // never meets one still on its way out.
  const frame = well.getBoundingClientRect();
  const layer = document.createElement('div');
  layer.setAttribute('aria-hidden', 'true');
  layer.inert = true;
  layer.style.cssText = `position:absolute;overflow:hidden;pointer-events:none;z-index:1;left:${well.scrollLeft}px;width:${well.clientWidth}px;height:${well.clientHeight}px`;
  for (const card of cards) {
    const r = card.getBoundingClientRect();
    if (r.bottom < frame.top || r.top > frame.bottom) continue;
    const copy = card.cloneNode(true) as HTMLElement;
    // A copied canvas is blank.
    const drawn = card.querySelectorAll('canvas');
    copy.querySelectorAll('canvas').forEach((c, i) => {
      if (drawn[i].width && drawn[i].height) c.getContext('2d')?.drawImage(drawn[i], 0, 0);
    });
    copy.style.cssText += `;position:absolute;margin:0;list-style:none;left:${r.left - frame.left - well.clientLeft}px;top:${r.top - frame.top - well.clientTop}px;width:${r.width}px;height:${r.height}px`;
    layer.append(copy);
  }

  remove();
  await tick();

  if (layer.childElementCount && well.isConnected) {
    // After the change, as the list may have scrolled up with it.
    if (getComputedStyle(well).position === 'static') well.style.position = 'relative';
    layer.style.top = `${well.scrollTop}px`;
    well.append(layer);
    for (const copy of layer.children) {
      copy.animate([{}, { transform: 'translateX(-60%)', opacity: 0 }], { duration: AWAY_MS, easing: 'ease-in', fill: 'forwards' });
    }
    setTimeout(() => layer.remove(), AWAY_MS);
  }
  if (!others) return;
  const left = items().filter((el) => was.has(el));
  const now = new Map(left.map((el) => [el, top(el)]));
  for (const [el, d] of moves(left, (el) => el.parentElement?.closest<HTMLElement>('ol > li') ?? null, was, now)) {
    el.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], {
      duration: MOVE_MS,
      delay: MOVE_AFTER_MS,
      easing: EASE,
      // Held where it was until then.
      fill: 'backwards',
    });
  }
}
