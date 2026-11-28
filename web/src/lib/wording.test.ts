// The app's own words (Phil, 2026-11-27): steps are jams and recipes and
// presets are setlists, in everything people read. The code keeps its
// names (StepDto, app.recipe, /api/presets), so this test reads the source
// and looks only where words reach the screen: text between tags, the
// attributes people see or hear (title, aria-label, placeholder, alt), and
// string literals that read as sentences (they contain a space), such as
// flash() notices and confirm() questions. Comments are skipped.
import { describe, expect, it } from 'vitest';

const OLD = /\b(steps?|recipes?|presets?)\b/i;

// Every component and module, as text (Vite reads them; tests are left out).
const SOURCES = import.meta.glob(['../**/*.svelte', '../**/*.ts', '!../**/*.test.ts'], {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>;

/** Source with comments blanked out, keeping line numbers. */
function stripComments(text: string): string {
  const blank = (m: string) => m.replace(/[^\n]/g, ' ');
  return text
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/(^|[^:'"`\\])\/\/[^\n]*/g, (m, pre: string) => pre + blank(m.slice(pre.length)));
}

/**
 * The string literals in a piece of JavaScript, with where each starts. A
 * template literal's `${...}` parts are code: they are blanked in the
 * literal and searched for literals of their own.
 */
function stringsIn(src: string): [number, string][] {
  const out: [number, string][] = [];
  let i = 0;
  // Read a quoted string starting at src[i] (the quote); returns its text.
  const quoted = (q: string): string => {
    const start = i++;
    let text = '';
    while (i < src.length && src[i] !== q) {
      if (src[i] === '\\') {
        text += src[i + 1] ?? '';
        i += 2;
        continue;
      }
      if (q === '`' && src[i] === '$' && src[i + 1] === '{') {
        i += 2;
        code('}');
        i++; // the closing brace
        text += ' ';
        continue;
      }
      if (q !== '`' && src[i] === '\n') break; // not a string after all
      text += src[i++];
    }
    i++; // the closing quote
    out.push([start, text]);
    return text;
  };
  // Scan code until `end` (a closing brace at depth 0), or the end.
  const code = (end?: string) => {
    let depth = 0;
    while (i < src.length) {
      const c = src[i];
      if (c === "'" || c === '"' || c === '`') {
        quoted(c);
        continue;
      }
      if (c === '{') depth++;
      if (c === '}') {
        if (depth === 0 && end) return;
        depth--;
      }
      i++;
    }
  };
  code();
  return out;
}

/** Places in one file where an old word reaches the screen. */
function leftovers(path: string, source: string): string[] {
  const text = stripComments(source);
  const blank = (m: string) => m.replace(/[^\n]/g, ' ');
  const found: string[] = [];
  const check = (src: string, re: RegExp, pick: (m: RegExpExecArray) => string) => {
    for (const m of src.matchAll(re)) {
      const s = pick(m);
      if (OLD.test(s)) {
        const line = src.slice(0, m.index ?? 0).split('\n').length;
        found.push(`${path.replace(/^\.\.\//, '')}:${line}: ${s.trim()}`);
      }
    }
  };
  // String literals that read as words to a person: they contain a space,
  // or they are a branch of a ternary (n === 1 ? 'step' : 'steps'). Other
  // single words ('step' as a kind or a key) are code. `base` is where
  // `src` starts in the file, for line numbers.
  const literals = (src: string, base = 0) => {
    for (const [at, lit] of stringsIn(src)) {
      const before = src.slice(Math.max(0, at - 80), at);
      const branch = /\?\s*$/.test(before) || /\?\s*(['"`])[^'"`]*\1\s*:\s*$/.test(before);
      // (A branch like `step:${id}` is a key, not a word.)
      const word = branch && /^[A-Za-z ]+$/.test(lit);
      if ((/\s/.test(lit.trim()) || word) && OLD.test(lit)) {
        const line = text.slice(0, base + at).split('\n').length;
        found.push(`${path.replace(/^\.\.\//, '')}:${line}: ${lit.trim()}`);
      }
    }
  };

  if (!path.endsWith('.svelte')) {
    literals(text);
    return [...new Set(found)];
  }
  // A component: its script, then its markup.
  const scripts = text.replace(/<script[\s\S]*?<\/script>|[^\n]/g, (m) => (m.startsWith('<script') ? m : ' '));
  literals(scripts);
  let markup = text.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/g, blank);
  // {expressions} in the markup are code, but their string literals may be
  // shown (title={on ? 'Turn this off' : '...'}). Check those, then blank
  // the expressions out, innermost first, leaving the plain text.
  for (let prev = ''; prev !== markup; ) {
    prev = markup;
    markup = markup.replace(/\{[^{}]*\}/g, (m, at: number) => {
      literals(m, at);
      return blank(m);
    });
  }
  // Text between tags, and the attributes people see or hear.
  check(markup, />([^<>]+)</g, (m) => m[1]);
  check(markup, /\b(?:title|aria-label|placeholder|alt|what)="([^"]*)"/g, (m) => m[1]);
  return [...new Set(found)];
}

describe('wording', () => {
  it('says jams and setlists, not steps, recipes or presets', () => {
    const all = Object.entries(SOURCES).flatMap(([path, text]) => leftovers(path, text));
    expect(Object.keys(SOURCES).length).toBeGreaterThan(20);
    expect(all).toEqual([]);
  });
});
