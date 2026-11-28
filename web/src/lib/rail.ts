// Placing the effect rail's menu (D-87), apart from its component
// (EffectRail.svelte) so it can be tested.

/**
 * Where the menu's top goes, in the rail's own pixels: its first effect
 * level with the group it came from (`firstRow` is how far down the menu
 * that row starts, below its heading), moved up as far as needed to keep
 * the whole menu inside the rail, and never above its top margin. A menu
 * taller than the rail starts at the margin and scrolls.
 */
export function menuTop(itemTop: number, firstRow: number, menuHeight: number, room: number, margin = 8): number {
  const level = itemTop - firstRow;
  return Math.max(margin, Math.min(level, room - margin - menuHeight));
}
