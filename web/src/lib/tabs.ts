// RX-UI: tabs that keep their own settings, the same in photoRx.
// Tabs that keep their own settings (0.11.0): Color balance's tones, Hue
// and saturation's colors, and the channels of Curves and Levels. Each tab
// holds the same settings; the master tab (RGB, All) under their plain
// names, the others as `TAB_NAME`, as glitchrx-core names them
// (`effects::Tabs`). To the recipe they are ordinary parameters: only the
// card shows them a tab at a time.
import { parseCurve } from './curve';
import type { EffectInfo, ParamInfo, Tabs } from './types';

/** The name of setting `param` (a plain name) in tab `tab`. */
export function tabParam(tabs: Tabs, tab: string, param: string): string {
  return tabs.master === tab ? param : `${tab}_${param}`;
}

/** Every parameter that belongs to some tab. */
export function tabbedNames(tabs: Tabs): Set<string> {
  return new Set(tabs.names.flatMap((t) => tabs.params.map((p) => tabParam(tabs, t, p))));
}

/** How a tab reads on its button: `RGB`, `Shadows`, `Reds`. */
export function tabLabel(tab: string): string {
  if (tab === 'rgb') return 'RGB';
  return tab.charAt(0).toUpperCase() + tab.slice(1);
}

/**
 * Whether a tab changes anything: any of its settings off the default. A
 * curve counts only when a point leaves the diagonal, so a point added on
 * the line does not mark the tab.
 */
export function tabChanged(info: EffectInfo, tabs: Tabs, tab: string, params: Record<string, string>): boolean {
  return tabs.params.some((p) => {
    const name = tabParam(tabs, tab, p);
    const value = params[name];
    if (value === undefined) return false;
    const spec = info.params.find((s) => s.name === name);
    if (spec?.kind === 'curve') {
      const pts = parseCurve(value);
      return !pts || pts.some(([x, y]) => x !== y);
    }
    return value !== spec?.default;
  });
}

/**
 * Several tabs' value of one setting, for a slider over them all (Hue and
 * saturation with several colors selected): the value when they agree,
 * or `null` with each one's for the help line ("Reds 10, Blues 30").
 */
export function mixed(names: string[], labels: string[], spec: ParamInfo, params: Record<string, string>): { value: string | null; each: string } {
  const values = names.map((n) => params[n] ?? spec.default);
  const same = values.every((v) => Number(v) === Number(values[0]));
  return {
    value: same ? values[0] : null,
    each: values.map((v, i) => `${labels[i]} ${v}`).join(', '),
  };
}

/**
 * A tabbed setting's help line, without the tab's name that starts it in
 * the reference ("Reds: turn the colors..."): the tab says that already.
 */
export function tabHelp(spec: ParamInfo, tabs: Tabs, plain: string): string {
  return spec.name === plain || !tabs.params.includes(plain) ? spec.help : spec.help.replace(/^[^:]+: /, '');
}

/**
 * An old step's values moved into the tab it targeted, as the server does
 * it (`recipe::move_into_tabs`): `tones=shadows,red=10` becomes
 * `shadows_red=10`; `range=reds+blues` gives both colors the values; a
 * choice that names no tab (`all`) is the master's.
 */
export function moveIntoTabs(
  params: Record<string, string>,
  into: { by: string; default: string },
  tabs: Tabs,
): Record<string, string> {
  const { [into.by]: chosen = into.default, ...rest } = params;
  let targets = chosen
    .split('+')
    .map((t) => t.trim())
    .filter((t) => tabs.names.includes(t));
  const master = tabs.master ?? tabs.names[0];
  if (!targets.length) targets = [master];
  const out: Record<string, string> = { ...rest };
  for (const p of tabs.params) {
    const v = rest[p];
    if (v === undefined) continue;
    delete out[p];
    for (const t of targets) out[tabParam(tabs, t, p)] = v;
  }
  return out;
}
