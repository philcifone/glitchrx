// RX-UI: the add tab's state, the same in photoRx.
// The add tab's state (D-86), shared by its component (EdgeTab.svelte,
// which drives it) and the jam list (StepStack.svelte), whose cards make
// room for the tab as it comes out.

import { roomFor } from './edgetab';

class EdgeTabState {
  /** How far the opened bottom bar reaches over the closed one, in px: it
   *  slides over the tab, which stays where it is (App.svelte). */
  covered = $state(0);
  /** Out (a green tab with a plus), or tucked away with a sliver showing. */
  shown = $state(false);
  /** How far out while a finger drags it (0 to 1), else null. */
  drag = $state<number | null>(null);
  /** Going back on its own (after a pause, or as the palette closes): slower and even. */
  gentle = $state(false);
  /** The palette's columns are open. */
  open = $state(false);
  /** The panel is so short that the tab stands beside the cards above the
   *  jams, which then make room for it too. */
  tight = $state(false);

  /** How much room the jam cards make for it, 0 to 1. */
  get room(): number {
    if (this.drag !== null) return roomFor(this.drag);
    return this.shown ? 1 : 0;
  }
}

export const edgeTab = new EdgeTabState();
