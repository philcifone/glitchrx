// RX-UI: moving older jams forward, a near copy of photoRx's.
// Steps saved by an older build made current in the page (D-56), for the
// recipe the page keeps in the browser (`glitchrx.recipe`). The setlist the
// server reads is upgraded by glitchrx-core itself. As photoRx 0.17.0's
// (its web/src/editor/lib/upgrade.ts).
import { moveIntoTabs } from './tabs';
import type { EffectInfo } from './types';

/**
 * A step saved with an older version of its effect, made current the way
 * the server does it (D-56): defaults that moved are written in with their
 * old value, and values move into the tab their step targeted, so the step
 * keeps its picture.
 *
 * The recipe kept in the browser did not record versions before 0.11.1,
 * so an unversioned step there may predate the tabs (0.11.0). The move
 * into tabs leaves a current step as it is (its plain names are the master
 * tab's, and the default choice is the master), so it runs on every
 * unversioned step of a tabbed effect, and so do the upgrades after it
 * (Hue and saturation's version 4), which such a step always predates.
 */
export function upgrade<S extends { effect_version?: number; params: Record<string, string> }>(
  s: S,
  info: EffectInfo | undefined,
): S {
  if (!info) return s;
  let version = s.effect_version;
  if (version === undefined) {
    const move = info.upgrades?.find((u) => u.into_tabs);
    if (!move?.into_tabs || !info.tabs) return s;
    let params = moveIntoTabs(s.params, move.into_tabs, info.tabs);
    for (const up of info.upgrades!) if (up.to > move.to) params = { ...up.fill, ...params };
    return { ...s, params };
  }
  let params = s.params;
  for (const up of info.upgrades ?? []) {
    if (version < up.to) {
      params = { ...up.fill, ...params };
      // Values that move into the tab the step targeted (0.11.0).
      if (up.into_tabs && info.tabs) params = moveIntoTabs(params, up.into_tabs, info.tabs);
      version = up.to;
    }
  }
  return params === s.params ? s : { ...s, params, effect_version: version };
}
