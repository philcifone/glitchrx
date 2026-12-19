import { describe, expect, it } from 'vitest';
import { mixed, moveIntoTabs, tabChanged, tabHelp, tabParam, tabbedNames } from './tabs';
import type { EffectInfo, ParamInfo, Tabs } from './types';

const HSL: Tabs = {
  names: ['all', 'reds', 'yellows', 'greens', 'cyans', 'blues', 'magentas'],
  master: 'all',
  params: ['hue', 'saturation', 'lightness'],
  multi: true,
};
const BALANCE: Tabs = { names: ['shadows', 'midtones', 'highlights'], master: null, params: ['red', 'green', 'blue'], multi: false };
const CURVES: Tabs = { names: ['rgb', 'red', 'green', 'blue'], master: 'rgb', params: ['points'], multi: false };

const int = (name: string): ParamInfo => ({ name, kind: 'int', min: -100, max: 100, default: '0', help: '', placement: false });
const curve = (name: string): ParamInfo => ({ name, kind: 'curve', default: '0:0/255:255', help: '', placement: false });
const info = (tabs: Tabs, params: ParamInfo[]) => ({ id: 'x', tabs, params }) as unknown as EffectInfo;

describe('tabs', () => {
  it('names the master tab plainly and the others with the tab first', () => {
    expect(tabParam(HSL, 'all', 'hue')).toBe('hue');
    expect(tabParam(HSL, 'reds', 'hue')).toBe('reds_hue');
    expect(tabParam(BALANCE, 'shadows', 'red')).toBe('shadows_red');
    expect(tabbedNames(CURVES)).toEqual(new Set(['points', 'red_points', 'green_points', 'blue_points']));
  });

  it('moves an old step into the tab it targeted, as the server does', () => {
    expect(moveIntoTabs({ tones: 'shadows', red: '10', luminosity: 'change' }, { by: 'tones', default: 'midtones' }, BALANCE)).toEqual({
      shadows_red: '10',
      luminosity: 'change',
    });
    expect(moveIntoTabs({ blue: '-12' }, { by: 'tones', default: 'midtones' }, BALANCE)).toEqual({ midtones_blue: '-12' });
    expect(moveIntoTabs({ range: 'reds+blues', saturation: '30' }, { by: 'range', default: 'all' }, HSL)).toEqual({
      reds_saturation: '30',
      blues_saturation: '30',
    });
    expect(moveIntoTabs({ range: 'all', hue: '5' }, { by: 'range', default: 'all' }, HSL)).toEqual({ hue: '5' });
    expect(moveIntoTabs({ channel: 'blue', points: '0:9/255:255' }, { by: 'channel', default: 'rgb' }, CURVES)).toEqual({
      blue_points: '0:9/255:255',
    });
  });

  it('marks a tab changed only when it changes something', () => {
    const c = info(CURVES, ['points', 'red_points', 'green_points', 'blue_points'].map(curve));
    expect(tabChanged(c, CURVES, 'red', { red_points: '0:0/128:128/255:255' })).toBe(false);
    expect(tabChanged(c, CURVES, 'red', { red_points: '0:0/128:140/255:255' })).toBe(true);
    expect(tabChanged(c, CURVES, 'rgb', { red_points: '0:0/128:140/255:255' })).toBe(false);
    const h = info(HSL, ['hue', 'reds_hue'].map(int));
    expect(tabChanged(h, HSL, 'reds', { reds_hue: '0' })).toBe(false);
    expect(tabChanged(h, HSL, 'reds', { reds_hue: '4' })).toBe(true);
  });

  it('says when several colors hold different values, and what they are', () => {
    const spec = int('saturation');
    expect(mixed(['reds_saturation', 'blues_saturation'], ['Reds', 'Blues'], spec, { reds_saturation: '10', blues_saturation: '30' })).toEqual({
      value: null,
      each: 'Reds 10, Blues 30',
    });
    expect(mixed(['reds_saturation', 'blues_saturation'], ['Reds', 'Blues'], spec, { reds_saturation: '10', blues_saturation: '10' }).value).toBe('10');
    expect(mixed(['reds_hue', 'blues_hue'], ['Reds', 'Blues'], spec, {}).value).toBe('0');
  });

  it('drops the tab name from a tabbed help line', () => {
    const spec = { ...int('reds_hue'), help: 'Reds: turn the colors' };
    expect(tabHelp(spec, HSL, 'hue')).toBe('turn the colors');
    expect(tabHelp({ ...int('black'), help: 'input black point: this value' }, CURVES, 'black')).toBe('input black point: this value');
  });
});
