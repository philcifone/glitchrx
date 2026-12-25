<!-- RX-UI: the histogram, the same in photoRx.
     The finished picture's histogram: under the photo on a phone, on top of
     the panel on a desktop. Colors, gray where all three
     meet; a tap switches to brightness and back. A light at each end is lit
     while something is lost there, and tapped, shows where on the photo. -->
<script lang="ts">
  import { clipping } from '../lib/clipping.svelte';
  import { countPixels, readPixels, shapes, shared, type Counts } from '../lib/counts';
  import { storageGet, storageSet } from '../lib/storage';

  let { src }: { src: string } = $props();

  const KEY = 'glitchrx.histogram';
  let plain = $state(storageGet(KEY) === 'brightness');
  function swap() {
    plain = !plain;
    storageSet(KEY, plain ? 'brightness' : 'colors');
  }

  let counts = $state.raw<Counts | null>(null);
  // One picture at a time, and then the newest: a fast slider makes them
  // quicker than a slow phone may count.
  let next: string | null = null;
  let busy = false;
  async function count(url: string) {
    next = url;
    if (busy) return;
    busy = true;
    while (next) {
      const now: string = next;
      next = null;
      try {
        const px = await readPixels(now, 640);
        if (px) counts = countPixels(px.data);
      } catch {
        // Replaced before it was read: the newer one follows.
      }
    }
    busy = false;
  }
  $effect(() => void count(src));

  const paths = $derived(
    !counts ? [] : plain ? shapes([counts.luma]) : shapes([counts.red, counts.green, counts.blue, shared(counts)]),
  );
  /** A few stray pixels are not worth a light. */
  const lit = (share: number | undefined) => (share ?? 0) > 0.0005;
</script>

<div class="histogram">
  <button class="drawing" onclick={swap} aria-label="Histogram: {plain ? 'brightness' : 'colors'}" title={plain ? 'Show the colors' : 'Show the brightness'}>
    <svg viewBox="0 0 255 100" preserveAspectRatio="none" aria-hidden="true">
      {#each paths as d, i (i)}<path {d} class={plain ? 'all' : ['red', 'green', 'blue', 'all'][i]} />{/each}
    </svg>
  </button>
  <button
    class={['light low', { lit: lit(counts?.low), on: clipping.low }]}
    aria-pressed={clipping.low}
    aria-label="Show where it is black"
    title="Show where it is black, with nothing left"
    onclick={() => (clipping.low = !clipping.low)}><i></i></button
  >
  <button
    class={['light high', { lit: lit(counts?.high), on: clipping.high }]}
    aria-pressed={clipping.high}
    aria-label="Show where it is blown out"
    title="Show where it is blown out"
    onclick={() => (clipping.high = !clipping.high)}><i></i></button
  >
</div>

<style>
  .histogram {
    position: relative;
    width: 100%;
    height: 100%;
    /* The gray, and how strong it all is: the place it sits in says. */
    --all: var(--histogram-gray, #a89984);
  }

  /* Bare: the editor makes its buttons keys. */
  .histogram button {
    border: none;
    border-radius: 0;
    background: none;
    box-shadow: none;
  }
  .histogram button::before,
  .histogram button::after {
    content: none;
  }

  .histogram .drawing {
    display: block;
    width: 100%;
    height: 100%;
    min-height: 0;
    padding: 0;
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
    opacity: var(--histogram-strength, 1);
  }
  .red {
    fill: #cc241d;
    opacity: 0.75;
  }
  .green {
    fill: #98971a;
    opacity: 0.7;
  }
  .blue {
    fill: #458588;
    opacity: 0.7;
  }
  .all {
    fill: var(--all);
  }

  /* A finger's width at each end, with a small light in its corner. */
  .histogram .light {
    position: absolute;
    top: 0;
    width: 36px;
    height: 100%;
    min-width: 0;
    min-height: 0;
    display: flex;
    align-items: flex-start;
    justify-content: flex-start;
    padding: 5px 4px;
  }
  .histogram .low {
    left: 0;
  }
  .histogram .high {
    right: 0;
    justify-content: flex-end;
  }
  .light i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.22;
    transition: 0.15s;
  }
  .low.lit i {
    opacity: 1;
    background: #83a5dc;
    box-shadow: 0 0 6px #83a5dc;
  }
  .high.lit i {
    opacity: 1;
    background: #fb4934;
    box-shadow: 0 0 6px #fb4934;
  }
  .on i {
    outline: 2px solid currentColor;
    outline-offset: 2px;
  }
</style>
