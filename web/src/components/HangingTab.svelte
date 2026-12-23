<!-- RX-UI: the hanging tab's drawing, a near copy of photoRx's. -->
<!-- The drawing of a tab hanging from the top edge (the family top bar,
     ~/.claude/patterns/top-bar.md and depth.md): its side and shadow, which
     stand still, then its cap: the face, the light on it, and the words.
     photoRx's, from ScanRx's TopBar.svelte.

     It goes inside the tab itself (class `tab name` or `tab end`), which
     sets the size, the press and the words' color; the shading is rx-ui's
     depth.css. The words are placed by the --cap-pad the tab sets. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { hangingCurve, tabShape } from '../lib/edgetab';

  let {
    id,
    w,
    h,
    visible,
    flip = false,
    children,
  }: {
    /** Names its gradients, so it must be the only one on the page. */
    id: string;
    /** The tab's measured width, and its depth from the screen's top edge. */
    w: number;
    h: number;
    /** How much of the depth is below the status bar: where the dome is. */
    visible: number;
    /** At the right of the screen: the name tab's mirror image. */
    flip?: boolean;
    children: Snippet;
  } = $props();

  // The curve leaves a narrow tab room for its icon.
  const shape = $derived(tabShape(w, h, hangingCurve(h, Math.min(52, w - 24)), !flip));
  const mirror = $derived(flip ? `translate(${w} 0) scale(-1 1)` : undefined);
  const top = $derived(h - visible);
</script>

<svg class="side" aria-hidden="true"><path d={shape.side} transform={mirror} /></svg>
<span class="cap">
  <svg class="shape" aria-hidden="true">
    <defs>
      <clipPath id="{id}-clip"><path d={shape.face} /></clipPath>
      <linearGradient id="{id}-up" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={top} y2={h}>
        <stop offset="0" class="up-top" />
        <stop offset="0.5" class="no-light" />
        <stop offset="0.5" class="no-shade" />
        <stop offset="1" class="up-foot" />
      </linearGradient>
      <linearGradient id="{id}-down" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={top} y2={h}>
        <stop offset="0" class="down-top" />
        <stop offset="0.5" class="no-shade" />
        <stop offset="0.5" class="no-light" />
        <stop offset="1" class="down-foot" />
      </linearGradient>
      <linearGradient id="{id}-lit" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="0" y2={h}>
        <stop offset="0" class="lit-top" />
        <stop offset="0.8" class="no-light" />
      </linearGradient>
    </defs>
    <g transform={mirror}>
      <path class="face" d={shape.face} />
      <path fill="url(#{id}-up)" d={shape.face} />
      <path fill="url(#{id}-down)" d={shape.face} />
      <g clip-path="url(#{id}-clip)">
        {#each [1, 2, 3, 4, 5] as n (n)}<path class="roll" style:--n={n} d={shape.line} />{/each}
        <path class="lit" stroke="url(#{id}-lit)" d={shape.line} />
      </g>
      <path class="darker" d={shape.face} />
    </g>
  </svg>
  <span class="words">{@render children()}</span>
</span>

<style>
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .cap {
    position: absolute;
    inset: 0;
    isolation: isolate;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--cap-pad);
  }
  .shape {
    z-index: -1;
  }
  .face {
    fill: var(--tab-face);
  }
  .words {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  /* A pressable tab takes taps on what is painted, not on the empty corner
     beyond its curve (the tab itself has pointer-events: none). */
  .face,
  .words {
    pointer-events: auto;
  }
</style>
