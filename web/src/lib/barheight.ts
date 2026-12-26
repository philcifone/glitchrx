// The opened bottom bar's height, as a share of the room there is (the
// jams' panel and the bar's own row), remembered on this device. A phone and
// a desktop have very different room, so each has its own.

import { TAB_FOOT, TAB_HEIGHT } from './edgetab';
import { storageGet, storageSet } from './storage';

/** A desktop's until dragged: its contents stand side by side, so it need not be tall. */
const DEFAULT = 0.4;
/** A phone's height above the closed bar until the user drags it: just under
 *  the add tab's plus, which stands in the middle of the tab (22 px high). In
 *  pixels, as the tab's place is the same on every phone. */
export const FIRST_ABOVE = TAB_FOOT + TAB_HEIGHT / 2 - 11 - 5;
/** Dragged to within this many pixels of the closed bar, it closes. */
export const CLOSE_BELOW = 40;

/** The least and most of `room` it takes, in pixels. The least shows the
 *  render's time and a jam or two; the most leaves what is `above` it: on a
 *  phone the panel's grabber, on a desktop some of the photo and the jams. */
export function limits(room: number, phone: boolean): { min: number; max: number; above: number } {
  const min = 116;
  const above = phone ? 12 : 240;
  return { min, max: Math.max(min, room - above), above };
}

/** The share a height of `h` pixels is, kept within the limits. */
export function shareOf(h: number, room: number, phone: boolean): number {
  if (room <= 0) return DEFAULT;
  const { min, max } = limits(room, phone);
  return Math.min(max, Math.max(min, h)) / room;
}

const key = (phone: boolean) => `glitchrx.barHeight.${phone ? 'phone' : 'desktop'}`;

/** The share the user left it at; null on a phone where they have not yet,
 *  which opens to `FIRST_ABOVE`. */
export function savedShare(phone: boolean): number | null {
  const n = Number(storageGet(key(phone)));
  if (n > 0 && n <= 1) return n;
  return phone ? null : DEFAULT;
}

export const saveShare = (share: number, phone: boolean): void => storageSet(key(phone), share.toFixed(4));
