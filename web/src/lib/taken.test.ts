// A taken name (D-93): the page asks about exactly the file the server
// names, never one it builds itself. On 2026-12-01 a page from an older
// build asked "Update IMG_3444-glitch.glrx?" while the file at risk was
// IMG_3444-glitch.jpg: it had added ".glrx" to the typed name on its own.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, TakenError, saveOnServer, saveTo } from './api';
import type { ExportOptions, RecipeDto } from './types';

const recipe = { encoding: 'ulaw', steps: [] } as unknown as RecipeDto;
const jpeg: ExportOptions = { format: 'jpeg', quality: 100, file_name: 'IMG_3444-glitch' };

/** Answer every fetch with this status, headers and JSON body. */
function answer(status: number, body: unknown, headers: Record<string, string> = {}) {
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => new Response(status === 204 ? null : JSON.stringify(body), { status, headers })),
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('a taken name', () => {
  const taken = { error: '~/Pictures/glitch/IMG_3444-glitch.jpg already exists', file: 'IMG_3444-glitch.jpg', replaceable: true };

  it('names the file the server names, for Save As', async () => {
    answer(409, taken, { 'x-taken': '1' });
    const e = await saveTo('d', recipe, jpeg, 'Pictures/glitch', 'IMG_3444-glitch', true).catch((e) => e);
    expect(e).toBeInstanceOf(TakenError);
    expect(e.file).toBe('IMG_3444-glitch.jpg');
    expect(e.replaceable).toBe(true);
  });

  it('names the file the server names, next to the original', async () => {
    answer(409, { ...taken, file: 'IMG_3444-glitch.setlist.toml', replaceable: false }, { 'x-taken': '1' });
    const e = await saveOnServer('d', recipe, jpeg, true).catch((e) => e);
    expect(e).toBeInstanceOf(TakenError);
    expect(e.file).toBe('IMG_3444-glitch.setlist.toml');
    expect(e.replaceable).toBe(false);
  });

  it('is not guessed from a project switch either', async () => {
    // Even saving a project, the name shown is the server's, as it is.
    answer(409, { ...taken, file: 'IMG_3444-glitch.glrx' }, { 'x-taken': '1' });
    const e = await saveTo('d', recipe, { ...jpeg, project: true }, 'Pictures/glitch', 'IMG_3444-glitch', false).catch((e) => e);
    expect(e.file).toBe('IMG_3444-glitch.glrx');
  });

  it('is only a question when the server marks it so', async () => {
    // A plain 409 (another refusal) is an error to show, not a question.
    answer(409, { error: 'nope' });
    const e = await saveTo('d', recipe, jpeg, 'x', 'y', false).catch((e) => e);
    expect(e).toBeInstanceOf(ApiError);
    expect(e).not.toBeInstanceOf(TakenError);
    expect(e.message).toBe('nope');
  });

  it('checks without saving', async () => {
    answer(204, null);
    await expect(saveTo('d', recipe, jpeg, 'x', 'y', true, undefined, true)).resolves.toEqual([]);
    await expect(saveOnServer('d', recipe, jpeg, true, undefined, true)).resolves.toEqual([]);
  });
});

// The dialog's own source: it shows the server's name and builds none.
const DIALOG = Object.values(
  import.meta.glob('../components/TakenDialog.svelte', { query: '?raw', import: 'default', eager: true }) as Record<string, string>,
)[0];

describe('TakenDialog', () => {
  it("shows the server's file name as its title", () => {
    expect(DIALOG).toMatch(/<h2 id="taken-title">\{ask\.file/);
  });

  it('adds no extension of its own', () => {
    const markup = DIALOG.slice(DIALOG.indexOf('</script>'));
    expect(markup).not.toMatch(/\.(glrx|jpe?g|png|tiff?|webp|avif)\b/i);
  });
});
