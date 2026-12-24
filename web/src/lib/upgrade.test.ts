import { describe, expect, it } from 'vitest';
import { upgrade } from './upgrade';
import type { EffectInfo } from './types';

// As photoRx 0.17.0's test. Color balance as glitchrx-core 0.11.0 lists it:
// version 3, tabs by tone.
const BALANCE = {
  id: 'balance',
  version: 3,
  params: [],
  upgrades: [
    { to: 2, fill: { red: '12', blue: '-12' } },
    { to: 3, fill: {}, into_tabs: { by: 'tones', default: 'midtones' } },
  ],
  tabs: { names: ['shadows', 'midtones', 'highlights'], master: null, params: ['red', 'green', 'blue'], multi: false },
} as unknown as EffectInfo;

const HSL = {
  id: 'hsl',
  version: 4,
  params: [],
  upgrades: [
    { to: 2, fill: { saturation: '30' } },
    { to: 3, fill: {}, into_tabs: { by: 'range', default: 'all' } },
    { to: 4, fill: { lighten: 'flat' } },
  ],
  tabs: {
    names: ['all', 'reds', 'yellows', 'greens', 'cyans', 'blues', 'magentas'],
    master: 'all',
    params: ['hue', 'saturation', 'lightness'],
    multi: true,
  },
} as unknown as EffectInfo;

describe('upgrade', () => {
  it('fills moved defaults and moves values into their tab, as the server does', () => {
    const s = upgrade({ effect_version: 1, params: { tones: 'shadows' } }, BALANCE);
    expect(s).toEqual({ effect_version: 3, params: { shadows_red: '12', shadows_blue: '-12' } });
  });

  it('leaves a current step alone', () => {
    const s = { effect_version: 3, params: { highlights_red: '5' } };
    expect(upgrade(s, BALANCE)).toBe(s);
  });

  it('moves an unversioned jam kept from before the tabs, and keeps a current one as it is', () => {
    expect(upgrade({ params: { tones: 'highlights', red: '10' } }, BALANCE).params).toEqual({ highlights_red: '10' });
    expect(upgrade({ params: { range: 'reds+blues', hue: '8' } }, HSL).params).toEqual({ lighten: 'flat', reds_hue: '8', blues_hue: '8' });
    // Already in the current shape: the move changes nothing.
    expect(upgrade({ params: { shadows_red: '4', luminosity: 'keep' } }, BALANCE).params).toEqual({
      shadows_red: '4',
      luminosity: 'keep',
    });
    expect(upgrade({ params: { hue: '3', reds_saturation: '9' } }, HSL).params).toEqual({ lighten: 'flat', hue: '3', reds_saturation: '9' });
  });

  it('keeps the old Lightness on a jam from before the soft one, and leaves a new jam its own', () => {
    expect(upgrade({ effect_version: 3, params: { lightness: '30' } }, HSL)).toEqual({ effect_version: 4, params: { lighten: 'flat', lightness: '30' } });
    const now = { effect_version: 4, params: { lightness: '30' } };
    expect(upgrade(now, HSL)).toBe(now);
  });

  it('leaves an unknown effect alone', () => {
    const s = { params: { a: '1' } };
    expect(upgrade(s, undefined)).toBe(s);
  });
});
