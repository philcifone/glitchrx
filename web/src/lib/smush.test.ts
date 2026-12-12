import { describe, expect, it } from 'vitest';
import { onlyKept, savesJams, withoutKeptJams } from './smush';
import type { RecipeState, StepDto, StepState } from './types';

/** A jam naming a picture or sound by id (in `params.with`), if any. */
const jam = (uid: string, asset?: string): StepState =>
  ({ uid, effect: 'vocoder', seed: '1', params: asset ? { with: asset } : {}, enabled: true }) as unknown as StepState;
const ids = (s: StepDto) => (s.params.with ? [s.params.with] : []);

describe('what a project keeps of a smush', () => {
  // Kept jams: one names picture p1 (theirs alone), one sound s1 (shared
  // with a jam below). Below: s1 and picture p2.
  const kept = [jam('a', 'p1'), jam('b', 's1')];
  const below = [jam('c', 's1'), jam('d', 'p2')];
  const recipe = {
    steps: below,
    pictures: { p1: 'shapes.png', p2: 'texture.png' },
    sounds: { s1: 'song.wav' },
    smush: { picture: 'f00', count: 2, jams: kept, keep: false },
  } as unknown as RecipeState;

  it('finds the pictures and sounds only the smushed jams use', () => {
    expect(onlyKept(kept, below, ids)).toEqual(['p1']);
    expect(onlyKept(kept, [], ids)).toEqual(['p1', 's1']);
    expect(onlyKept([], below, ids)).toEqual([]);
  });

  it('keeps the jams unless Keep is off', () => {
    expect(savesJams(recipe)).toBe(false);
    expect(savesJams({ ...recipe, smush: { ...recipe.smush!, keep: undefined } })).toBe(true);
    expect(savesJams({ ...recipe, smush: undefined })).toBe(true);
  });

  it('leaves out the jams and only what they used, nothing below', () => {
    const lean = withoutKeptJams(recipe, onlyKept(kept, below, ids));
    expect(lean.smush).toEqual({ picture: 'f00', count: 2, jams: [], keep: false });
    expect(lean.steps).toBe(below);
    expect(lean.pictures).toEqual({ p2: 'texture.png' });
    expect(lean.sounds).toEqual({ s1: 'song.wav' });
    // The open page's setlist is untouched.
    expect(recipe.smush!.jams).toHaveLength(2);
    expect(recipe.pictures).toHaveProperty('p1');
  });

  it('drops an emptied list altogether', () => {
    const lean = withoutKeptJams({ ...recipe, pictures: { p1: 'shapes.png' } }, ['p1']);
    expect(lean.pictures).toBeUndefined();
  });
});
