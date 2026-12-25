import { describe, expect, it } from 'vitest';
import { canvasOf, fitSize } from './canvas';

describe('canvas size', () => {
  it('fits like the server', () => {
    expect(fitSize(6240, 4160, 2048, 2048)).toEqual([2048, 1365]);
    expect(fitSize(4160, 6240, 1024, 1024)).toEqual([682, 1024]);
    expect(fitSize(600, 400, 4096, 4096)).toEqual([600, 400]);
    // The core's own test case: 480x320 into 200x200.
    expect(fitSize(480, 320, 200, 200)).toEqual([200, 133]);
  });
});

describe('canvasOf', () => {
  const photo = { w: 3000, h: 2000 };
  const crop = { x: 0, y: 0, w: 0.5, h: 1 };

  it('turns, crops, then shrinks to the work size', () => {
    expect(canvasOf({}, photo)).toEqual(photo);
    expect(canvasOf({ frame: { turns: 1 } }, photo)).toEqual({ w: 2000, h: 3000 });
    expect(canvasOf({ crop }, photo)).toEqual({ w: 1500, h: 2000 });
    expect(canvasOf({ crop, frame: { turns: 3 } }, photo)).toEqual({ w: 1000, h: 3000 });
    expect(canvasOf({ crop, work_size: 1000 }, photo)).toEqual({ w: 750, h: 1000 });
  });

  it('cuts the frame last with a crop of the result', () => {
    expect(canvasOf({ crop, crop_result: true, work_size: 1500 }, photo)).toEqual({ w: 750, h: 1000 });
  });
});
