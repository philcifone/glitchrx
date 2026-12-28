import { describe, expect, it } from 'vitest';
import { headline, heavyWords, parseJams, rest, rows, shownMs, subline, type Render } from './readout';

const jams = ['pixelsort', 'echo', 'chorus'].map((effect, i) => ({ n: i + 1, name: effect, effect }));
const render = (header: string, over: Partial<Render> = {}): Render => ({
  ms: 100,
  exact: true,
  heavy: false,
  remembered: false,
  jams,
  times: parseJams(header),
  id: null,
  ...over,
});

describe('parseJams', () => {
  it('reads the header', () => {
    expect(parseJams('1/3 412.0,7.5')).toEqual({ kept: 1, total: 3, ms: [412, 7.5] });
  });
  it('reads one where nothing ran, its trailing space trimmed by HTTP', () => {
    expect(parseJams('3/3')).toEqual({ kept: 3, total: 3, ms: [] });
    expect(parseJams('0/2 ')).toEqual({ kept: 0, total: 2, ms: [] });
  });
  it('gives nothing for no header, or nonsense', () => {
    expect(parseJams(null)).toBeNull();
    expect(parseJams('soon')).toBeNull();
    expect(parseJams('0/2 1.2.3,4')).toBeNull();
  });
});

describe('rows', () => {
  it('marks the kept jams and the slowest', () => {
    const r = rows(render('1/3 20,80'));
    expect(r.map((x) => x.state)).toEqual(['kept', 'ran', 'ran']);
    expect(r.map((x) => x.share)).toEqual([0, 0.25, 1]);
    expect(r.map((x) => x.slowest)).toEqual([false, false, true]);
  });
  it('calls no jam slowest when only one ran', () => {
    expect(rows(render('2/3 80')).some((x) => x.slowest)).toBe(false);
  });
  it('says which jam a stopped render was in', () => {
    const r = rows(render('0/3 900', { heavy: true }));
    expect(r.map((x) => x.state)).toEqual(['ran', 'stopped', 'waiting']);
  });
  it('shows no times that are not these jams\'', () => {
    expect(rows(render('0/2 1,2'))).toEqual([]);
  });
});

describe('the words', () => {
  it('counts what ran', () => {
    expect(subline(render('0/3 1,2,3'))).toBe('exact, all 3 jams ran');
    expect(subline(render('2/3 3', { exact: false }))).toBe('approximate, 1 of 3 jams ran');
    expect(subline(render('3/3'))).toBe('exact, no jam had to run');
    expect(subline(render('0/0', { jams: [] }))).toBe('exact, no jams');
  });
  it('says when it stopped, and that a remembered one did not run', () => {
    expect(headline(render('0/3 9', { heavy: true, ms: 3002 }))).toBe('Stopped at 3 s');
    expect(headline(render('0/3 9', { remembered: true }))).toBe('Remembered');
    expect(subline(render('0/3 9', { remembered: true }))).toBe('exact, made earlier in 100 ms');
  });
  it('has the rest, never below nothing, and none for a stopped one', () => {
    expect(rest(render('0/3 10,20,30'))).toBe(40);
    expect(rest(render('0/3 50,50,1'))).toBe(0);
    expect(rest(render('0/3 9', { heavy: true }))).toBeNull();
  });
  it('never shows a jam that ran as 0 ms', () => {
    expect([shownMs(0.2), shownMs(0.6), shownMs(412.4)]).toEqual(['<1 ms', '1 ms', '412 ms']);
  });
});

describe('heavyWords', () => {
  it('splits what happened from what to know', () => {
    expect(heavyWords('too heavy to preview exactly (over 30 s); export still works')).toEqual({
      title: 'Too heavy to preview exactly',
      detail: 'Stopped after 30 s. Export still works.',
    });
  });
  it('shows other words as they are', () => {
    expect(heavyWords('too heavy to show the mask live')).toEqual({ title: 'Too heavy to show the mask live', detail: '' });
  });
});
