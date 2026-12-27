// Every mask is one of the setlist's (Masks), whoever asked for it.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { StepState } from './types';

vi.mock('./api', async (original) => {
  // Nothing here waits on the server.
  const never = () => new Promise(() => {});
  const real = await original<Record<string, unknown>>();
  return Object.fromEntries(Object.entries(real).map(([k, v]) => [k, typeof v === 'function' && k !== 'ApiError' ? never : v]));
});

const { App } = await import('./app.svelte');
type App = InstanceType<typeof App>;
const step = (uid: string, effect: string, more: Partial<StepState> = {}): StepState => ({ uid, effect, params: {}, seed: '1', enabled: true, ...more }) as StepState;
const uses = (mask: number) => ({ op: [{ shape: 'mask' as const, mode: 'add' as const, mask }] });
const rect = { shape: 'rect' as const, mode: 'add' as const, center: [0.5, 0.5] as [number, number], size: [0.2, 0.2] as [number, number] };
const range = { shape: 'brightness' as const, mode: 'add' as const, low: 0, high: 1, soft: 0 };

let app: App;
const names = () => (app.recipe.masks ?? []).map((m) => m.name);
beforeEach(() => {
  app = new App();
  app.doc = { id: 'a', name: 'a.jpg', width: 100, height: 60 } as unknown as App['doc']; // undo needs one
  app.recipe.steps = [step('a', 'exposure'), step('b', 'vibrance')];
  app.changed();
});

describe('a mask made for a step', () => {
  it('goes into Masks under its name, on that step, and opens', () => {
    app.addComponent('a', 'rect');
    expect(names()).toEqual([app.stepName(app.recipe.steps[0])]);
    expect(app.recipe.steps[0].mask).toEqual(uses(1));
    expect(app.maskTarget).toMatchObject({ listed: true, number: 1, on: names(), from: { id: 'a' } });
    app.addComponent('a', 'ellipse');
    expect(app.recipe.masks![0].op!.map((o) => o.shape)).toEqual(['rect', 'ellipse']);
  });

  it('is gone with the first part undone, and when nothing was drawn', () => {
    app.addComponent('a', 'rect');
    app.undo();
    expect([app.masking, names(), app.recipe.steps[0].mask]).toEqual([null, [], undefined]);
    app.addComponent('a', 'brush');
    app.stopMasking();
    expect([names(), app.recipe.steps[0].mask]).toEqual([[], undefined]);
  });

  it('is shared by a duplicate and by a step that takes it', () => {
    app.addComponent('a', 'rect');
    app.stopMasking();
    app.duplicateStep('a');
    app.addComponent('b', { shape: 'mask', mode: 'add', mask: 1 });
    expect(app.masking).toBeNull();
    expect(app.recipe.steps.map((s) => s.mask)).toEqual([uses(1), uses(1), uses(1)]);
  });

  it('stays in Masks when the step goes', () => {
    app.addComponent('a', 'rect');
    app.removeSteps(['a']);
    expect(app.masking).toBeNull();
    expect(names()).toHaveLength(1);
  });

  it('emptied while two steps use it, shows nowhere, not everywhere', () => {
    app.addComponent('a', 'rect');
    app.addComponent('b', { shape: 'mask', mode: 'add', mask: 1 });
    app.selectComponent('a', 0);
    app.removeMaskOps(app.masking!, [0]);
    app.stopMasking();
    expect(app.recipe.steps.map((s) => s.mask)).toEqual([uses(1), uses(1)]);
  });
});

it('emptied on its one step, it is gone from both', () => {
  app.addComponent('a', 'rect');
  app.removeMaskOps(app.masking!, [0]);
  expect([app.masking, names(), app.recipe.steps[0].mask]).toEqual([null, [], undefined]);
});

describe('a mask on two steps', () => {
  beforeEach(() => {
    app.addComponent('a', 'rect');
    app.stopMasking();
    app.addComponent('b', { shape: 'mask', mode: 'add', mask: 1 });
    app.selectComponent('b', 0);
  });

  it('is renamed for both by Done', () => {
    app.maskDraft = 'Cab';
    app.stopMasking();
    expect(names()).toEqual(['Cab']);
    expect(app.recipe.steps.map((s) => s.mask)).toEqual([uses(1), uses(1)]);
  });

  it('is split off for the step it was opened from', () => {
    app.maskDraft = 'Cab';
    app.splitMask();
    expect(names()[1]).toBe('Cab');
    expect(app.recipe.steps.map((s) => s.mask)).toEqual([uses(1), uses(2)]);
    expect(app.maskTarget).toMatchObject({ name: 'Cab', from: { id: 'b' } });
    expect(app.maskTarget!.on).toHaveLength(1);
  });

  const shapes = () => app.recipe.masks!.map((m) => m.op!.map((o) => o.shape));

  it('goes back to how it was opened when the changes become a new mask', () => {
    app.addComponent(app.masking!, 'ellipse');
    app.updateMaskOp(app.masking!, 0, { center: [0.1, 0.1] });
    const first = names()[0];
    app.maskDraft = 'Cab';
    app.splitMask();
    expect(names()).toEqual([first, 'Cab']);
    expect(shapes()).toEqual([['rect'], ['rect', 'ellipse']]);
    expect(app.recipe.masks![0].op![0]).not.toMatchObject({ center: [0.1, 0.1] });
    expect(app.recipe.masks![1].op![0]).toMatchObject({ center: [0.1, 0.1] });
    app.undo();
    expect([names(), shapes()]).toEqual([[first], [['rect', 'ellipse']]]);
  });

  it('keeps the changes on both by Done, or by a new name for both', () => {
    app.addComponent(app.masking!, 'ellipse');
    app.renameMask(1, 'Both');
    app.addComponent(app.masking!, 'rect');
    app.maskDraft = 'Cab';
    app.splitMask();
    // What was there when it was renamed was meant for both.
    expect(shapes()).toEqual([['rect', 'ellipse'], ['rect', 'ellipse', 'rect']]);
    app.stopMasking();
    app.selectComponent('a', 0);
    app.addComponent(app.masking!, 'ellipse');
    app.stopMasking();
    expect(shapes()[0]).toEqual(['rect', 'ellipse', 'ellipse']);
  });

  it('is still for its step after a paste, and after a look at another mask', () => {
    app.copyMaskOps(app.masking!);
    app.pasteMaskOps(app.masking!);
    expect(app.maskTarget!.from).toMatchObject({ id: 'b' });
    app.recipe.masks!.push({ name: 'Other', op: [rect] });
    app.editMask(2);
    app.stopMasking();
    app.maskDraft = 'Cab';
    app.splitMask();
    expect(shapes()).toEqual([['rect'], ['rect'], ['rect', 'rect']]);
  });

  it('comes off one, and is deleted only when nothing uses it', () => {
    app.takeOffMask('b', true);
    expect([app.recipe.steps[1].mask, names().length]).toEqual([undefined, 1]);
    app.takeOffMask('a', true);
    expect([app.recipe.steps[0].mask, names().length]).toEqual([undefined, 0]);
  });
});

describe("a step's own mask, from an older edit", () => {
  it('joins Masks when it is opened, switched off or not', () => {
    app.recipe.steps[0].mask = { off: true, invert: true, op: [{ ...rect, mode: 'subtract' }] };
    app.selectComponent('a', 0);
    expect(app.recipe.masks).toEqual([{ name: names()[0], invert: true, op: [{ ...rect, mode: 'subtract' }] }]);
    expect(app.recipe.steps[0].mask).toEqual({ off: true, ...uses(1) });
  });

  it('joins it as it is when a part reads the picture at its step', () => {
    app.recipe.steps[0].mask = { op: [range] };
    app.selectComponent('a', 0);
    expect([app.maskTarget!.listed, app.recipe.masks![0].op]).toEqual([true, [range]]);
  });
});

describe('the Masks card', () => {
  it('is out with the first mask, or when asked for', () => {
    app.setTool({ list: false });
    expect(app.maskListOpen).toBe(false);
    app.toggleMaskList();
    expect(app.maskListOpen).toBe(true);
    app.toggleMaskList();
    app.addComponent('a', 'rect');
    expect(app.maskListOpen).toBe(true);
  });
});
