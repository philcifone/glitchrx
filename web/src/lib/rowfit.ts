// RX-UI: how wide a card's one-line settings (SliderRow) make their name and
// value columns, so that the sliders get the rest. photoRx to have the same.
//
// Each card fits its own: the name column is its longest name, measured, and
// the value column the longest value its sliders can reach, not the one shown
// now, so a slider never moves or resizes under the finger that drags it.
import { percentScale, pxScale, rowsScale, SLIDER_STEPS, sliderScale, type SliderScale } from 'rx-ui/slider';
import type { ParamInfo } from './types';

/** Characters in the longest value a scale gives, kept for each scale. */
const known = new Map<string, number>();
function longest(key: string, scale: () => SliderScale): number {
  let n = known.get(key);
  if (n === undefined) {
    const s = scale();
    n = 0;
    for (let t = 0; t <= SLIDER_STEPS; t++) n = Math.max(n, String(s.fromSlider(t)).length);
    known.set(key, n);
  }
  return n;
}

/** Characters the value of `spec` may need: at any place of its slider, and as
 *  it is now (a typed one can be longer). A region keeps a width of its own. */
export function valueChars(spec: ParamInfo, value: string = spec.default): number {
  let n = 0;
  if (spec.kind === 'int' || spec.kind === 'float') {
    const [min, max, int] = [spec.min ?? 0, spec.max ?? 1, spec.kind === 'int'];
    n = longest(`${min} ${max} ${int}`, () => sliderScale(min, max, int));
  } else if (spec.kind === 'size') {
    const unit = /(%|px|rows?)\s*$/.exec(value)?.[1];
    if (unit === '%') n = longest('%', () => percentScale) + 1;
    else if (unit === 'px') n = longest('px', () => pxScale) + 2;
    else if (unit) n = longest('rows', () => rowsScale) + 4;
  } else return 0;
  return Math.max(n, value.length);
}

/** Keeps `--name-w` on every card of a list at its longest name. A mutation
 *  observer runs before the page is painted, so a change never shows. */
export function fitNames(list: HTMLElement): () => void {
  const fit = () => {
    const widest = new Map<HTMLElement, number>();
    for (const name of list.querySelectorAll<HTMLElement>('.slider-row > .name')) {
      const card = name.closest<HTMLElement>('article, li');
      if (card) widest.set(card, Math.max(widest.get(card) ?? 0, name.offsetWidth));
    }
    for (const [card, w] of widest) {
      const px = `${w + 1}px`; // offsetWidth rounds
      if (card.style.getPropertyValue('--name-w') !== px) card.style.setProperty('--name-w', px);
    }
  };
  const seen = new MutationObserver(fit);
  seen.observe(list, { childList: true, characterData: true, subtree: true });
  fit();
  // Again once the app's own font is in.
  void document.fonts?.ready.then(fit);
  return () => seen.disconnect();
}
