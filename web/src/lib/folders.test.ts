import { describe, expect, it } from 'vitest';
import { shownFolder } from './folders';

describe('folders on the server', () => {
  it('shows home folders with a tilde and others in full', () => {
    expect(shownFolder('')).toBe('~/');
    expect(shownFolder('Pictures/out')).toBe('~/Pictures/out');
    expect(shownFolder('/srv/photos/2024')).toBe('/srv/photos/2024');
    expect(shownFolder(null)).toBe('Not chosen');
    expect(shownFolder(undefined, 'none')).toBe('none');
  });
});
