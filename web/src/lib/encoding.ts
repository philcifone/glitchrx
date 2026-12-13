// The encodings as the Source card offers them (0.10.1): first a sample
// size (8-bit, 16-bit, 24-bit, or a telephone law), then the one choice
// within it (sign, byte order, or which law). The server's list decides
// which encodings exist; this only groups and names them.

export interface EncodingFamily {
  id: string;
  /** The size's label: "16-bit". */
  label: string;
  /** What the second row chooses: "Byte order". */
  choice: string;
  /** Its encodings, in the order the second row shows them. */
  members: { id: string; label: string }[];
}

/** The sizes, in order, and what their second row chooses. */
const SIZES: { id: string; label: string; choice: string }[] = [
  { id: '8', label: '8-bit', choice: 'Sign' },
  { id: '16', label: '16-bit', choice: 'Byte order' },
  { id: '24', label: '24-bit', choice: 'Byte order' },
  { id: 'law', label: 'Law', choice: 'Law' },
];

/** Each known encoding's label in its second row, in that row's order. */
const MEMBERS: [string, string][] = [
  ['u8', 'Unsigned'],
  ['s8', 'Signed'],
  ['s16le', 'Little-endian'],
  ['s16be', 'Big-endian'],
  ['s24le', 'Little-endian'],
  ['s24be', 'Big-endian'],
  ['ulaw', 'μ-law'],
  ['alaw', 'A-law'],
];

/** The size an encoding belongs to, from its name: `s16le` is 16-bit. */
export function familyOf(id: string): string {
  if (/law$/.test(id)) return 'law';
  const bits = /^[us](\d+)/.exec(id)?.[1];
  return bits ?? 'other';
}

/** The server's encodings grouped by size, sizes in order; any the
 *  card does not know go last under Other, named as they are. */
export function encodingFamilies(ids: string[]): EncodingFamily[] {
  const order = (id: string) => {
    const i = MEMBERS.findIndex(([m]) => m === id);
    return i < 0 ? MEMBERS.length : i;
  };
  const label = (id: string) => MEMBERS.find(([m]) => m === id)?.[1] ?? id;
  const sizes = [...SIZES, { id: 'other', label: 'Other', choice: 'Encoding' }];
  return sizes
    .map((s) => ({
      ...s,
      members: ids
        .filter((id) => familyOf(id) === s.id)
        .sort((a, b) => order(a) - order(b))
        .map((id) => ({ id, label: label(id) })),
    }))
    .filter((f) => f.members.length > 0);
}

/** The encoding to choose on moving to another size: the one at the same
 *  place in its row (the second stays second), or its first when the row
 *  is shorter. */
export function switchFamily(current: string, to: EncodingFamily, families: EncodingFamily[]): string {
  const from = families.find((f) => f.members.some((m) => m.id === current));
  const at = from ? from.members.findIndex((m) => m.id === current) : 0;
  return (to.members[at] ?? to.members[0]).id;
}
