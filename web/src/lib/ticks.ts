// RX-UI: slider ticks, the same in photoRx.
// Text with `backticked` names in it, as the effects' write-ups are
// (crates/glitchrx-core/src/effects), split so the names can be set as code.

export interface Piece {
  text: string;
  code: boolean;
}

/** Split on backticks: every other piece is code. An unclosed tick stays text. */
export function ticks(s: string): Piece[] {
  const parts = s.split('`');
  // An even count of parts means an odd count of ticks: the last one is unclosed.
  if (parts.length % 2 === 0) {
    const tail = parts.pop()!;
    parts[parts.length - 1] += '`' + tail;
  }
  return parts.map((text, i) => ({ text, code: i % 2 === 1 })).filter((p) => p.text);
}
