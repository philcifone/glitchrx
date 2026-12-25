// RX-UI: a long file name cut in its middle, copied from photoRx.
// A file name too long for its line gives way in its middle: the start and
// the ending are drawn as two pieces, and only the start is cut short (CSS).
// The ending holds the frame's number and the format, which tell files apart.

/** How much of the end is always shown: "DSCF2043-2.JPG". */
const TAIL = 14;

export function splitName(name: string): [head: string, tail: string] {
  const chars = [...name]; // whole characters, never half of a pair
  const cut = Math.max(0, chars.length - TAIL);
  return [chars.slice(0, cut).join(''), chars.slice(cut).join('')];
}
