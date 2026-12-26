// RX-UI: a deleted step's animation, the same in photoRx.
// The card slips off to the left and fades while its gap closes behind it, the
// cards below following: one movement, under half a second. Without it,
// deleting one of two steps alike would look as if nothing had happened.
//
// The step itself is gone at once (the photo, undo). What is seen to go is its
// old element, kept in a stand-in of the same size in the list, and only the
// stand-in's height is animated. The browser lays out the rest as it shrinks,
// so groups, what is under the list and the scroll position all keep up, with
// nothing to measure or move by hand.

import { flushSync } from 'svelte';

/** Air over the card that ends up at the pane's top (as rx-ui's `toTop`). */
const TOP_GAP = 8;
const SLIDE_MS = 240;
/** The fade ends first: what is left of the card is never seen squashed. */
const FADE_MS = 190;
const CLOSE_MS = 360;
/** The gap starts to close with the card on its way out. */
const CLOSE_AFTER_MS = 70;
/** Gathers speed and settles, so a long card does not snap shut. */
const CLOSE_EASE = 'cubic-bezier(0.5, 0, 0.15, 1)';

export interface Span {
  top: number;
  bottom: number;
}

/** The part of a card worth animating: what the pane shows of it. A long card
 *  is mostly out of sight, and closing all of it would send the list flying.
 *  `over` is how far the card reaches above its stand-in, `cut` how much of it
 *  was above the pane. Null when none of it shows. */
export function inSight(card: Span, pane: Span): { height: number; over: number; cut: number } | null {
  if (card.bottom <= pane.top + TOP_GAP || card.top >= pane.bottom) return null;
  const above = card.top < pane.top;
  // A little past the pane's foot, so its lower corners stay out of sight.
  const bottom = Math.min(card.bottom, pane.bottom + 16);
  return {
    height: bottom - (above ? pane.top + TOP_GAP : card.top),
    over: above ? TOP_GAP : 0,
    cut: above ? pane.top - card.top : 0,
  };
}

/** The items as seen to go: a group losing all of its items goes as one. */
function whole(items: HTMLElement[]): HTMLElement[] {
  const seen = items.map((el) => {
    const group = el.parentElement?.closest<HTMLElement>('ol > li');
    return group && [...group.querySelectorAll<HTMLElement>('ol > li')].every((x) => items.includes(x)) ? group : el;
  });
  return [...new Set(seen)];
}

/** Put a removed item's element in its stand-in, and play its leaving. */
function leave(item: HTMLElement, standIn: HTMLElement, { height, over, cut }: { height: number; over: number; cut: number }): Promise<unknown> {
  const gap = parseFloat(getComputedStyle(standIn.parentElement!).rowGap) || 0;
  item.style.cssText = `position:absolute;left:0;right:0;top:${-over}px;height:calc(100% + ${over}px);margin:0;list-style:none`;
  standIn.append(item);
  // The card's own box shrinks, so its lower corners stay round on the way.
  const box = item.classList.contains('panel') || item.classList.contains('group') ? item : (item.firstElementChild as HTMLElement);
  if (box !== item) box.style.height = '100%';
  box.style.minHeight = '0';
  box.style.overflow = 'hidden';
  if (cut) {
    box.style.borderTopLeftRadius = box.style.borderTopRightRadius = '0';
    box.scrollTop = cut;
  }

  const out = { duration: SLIDE_MS, easing: 'cubic-bezier(0.4, 0, 0.8, 0.6)', fill: 'forwards' } as const;
  item.animate([{}, { transform: 'translateX(-100%)' }], out);
  item.animate([{}, { opacity: 0 }], { ...out, duration: FADE_MS, easing: 'ease-in' });
  // The margin takes up the list's gap, so nothing jumps when the stand-in goes.
  return standIn.animate([{ height: `${height}px`, marginBottom: '0px' }, { height: '0px', marginBottom: `${-gap}px` }], {
    duration: CLOSE_MS,
    delay: CLOSE_AFTER_MS,
    easing: CLOSE_EASE,
    fill: 'forwards',
  }).finished;
}

/**
 * Remove `cards` (list items inside `well`, the part that scrolls) by calling
 * `remove`, showing them go.
 */
export function closeGap(cards: HTMLElement[], well: HTMLElement | null, remove: () => void): void {
  if (!well || !cards.length || matchMedia('(prefers-reduced-motion: reduce)').matches) return remove();
  const pane = well.getBoundingClientRect();
  const going = whole(cards);

  const shown = going.flatMap((item) => {
    const part = inSight(item.getBoundingClientRect(), pane);
    if (!part) return [];
    let next = item.nextElementSibling;
    while (next && going.includes(next as HTMLElement)) next = next.nextElementSibling;
    return [{ item, part, top: item.getBoundingClientRect().top, standIn: document.createElement('div'), list: item.parentElement!, next }];
  });
  // What must not move as the change is made: the first card that goes, or
  // when none is in sight, the first that stays.
  const stays = [...well.querySelectorAll<HTMLElement>('ol > li')].find((el) => el.getBoundingClientRect().top >= pane.top && !going.some((g) => g.contains(el)));
  const still = shown.length
    ? { el: shown[0].standIn, top: shown[0].part.cut ? pane.top + TOP_GAP : shown[0].top }
    : stays && { el: stays, top: stays.getBoundingClientRect().top };

  // Each stand-in takes its card's place before the card goes, so Edit mode's
  // own animate:flip finds nothing has moved.
  for (const { item, part, standIn } of shown) {
    standIn.className = 'leaving';
    standIn.setAttribute('aria-hidden', 'true');
    standIn.inert = true;
    standIn.style.cssText = `position:relative;flex:none;height:${part.height}px`;
    item.before(standIn);
    item.style.display = 'none';
  }
  // Chrome would hold the next card still and pull the ones above down.
  well.style.overflowAnchor = 'none';

  remove();
  flushSync();

  const left = shown.filter(({ item, standIn, list, next }) => {
    // Svelte may take the stand-in out with its card: an item can begin at a
    // marker of Svelte's before its element, and all from there on goes. Back
    // where it was, or over the words an emptied list shows.
    if (!standIn.isConnected && !item.isConnected && list.isConnected) {
      list.insertBefore(standIn, next?.parentElement === list ? next : list.querySelector(':scope > .none'));
    }
    // Its list went with it (Edit mode ends with the last step), or it stayed.
    if (standIn.isConnected && !item.isConnected) return true;
    standIn.remove();
    item.style.display = '';
    return false;
  });
  if (still?.el.isConnected) well.scrollTop += still.el.getBoundingClientRect().top - still.top;

  void Promise.allSettled(left.map(({ item, part, standIn }) => leave(item, standIn, part).finally(() => standIn.remove()))).then(() => {
    if (!well.querySelector('.leaving')) well.style.overflowAnchor = '';
  });
}
