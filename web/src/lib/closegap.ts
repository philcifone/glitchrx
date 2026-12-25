// RX-UI: closing the gap after a deleted step, the same in photoRx.
// The card goes at once, and the others move from where they were to where
// they now are: without that, deleting one of two steps alike would look as
// if nothing had happened.
//
// "Where they now are" is measured, not guessed: cards below come up; with
// the list scrolled to its end the ones above come down instead, since the
// list got shorter; and in a short list, losing its last card, none moves.

import { tick } from 'svelte';

const MOVE_MS = 240;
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

/** Call `remove`, which takes cards out of the lists inside `well` (the part
 *  that scrolls), and let the cards that are left fall into place. */
export async function closeGap(well: HTMLElement | null, remove: () => void): Promise<void> {
  if (!well || matchMedia('(prefers-reduced-motion: reduce)').matches) return remove();
  const top = (el: Element) => el.getBoundingClientRect().top;
  const items = () => [...well.querySelectorAll<HTMLElement>('ol > li')];
  const was = new Map(items().map((el) => [el, top(el)]));

  remove();
  await tick();

  const left = items().filter((el) => was.has(el));
  const now = new Map(left.map((el) => [el, top(el)]));
  for (const [el, d] of moves(left, (el) => el.parentElement?.closest<HTMLElement>('ol > li') ?? null, was, now)) {
    el.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], { duration: MOVE_MS, easing: EASE });
  }
}
