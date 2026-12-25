<!-- RX-UI: the clipping marks, the same in photoRx.
     What is blown out (red) or black (blue) in a picture on the stage,
     marked over it: the histogram's lights turn this on. The stage gives it
     the same place as the picture. -->
<script lang="ts">
  import { clipping } from '../lib/clipping.svelte';
  import { markPixels, readPixels } from '../lib/counts';

  let { src, x, y, w, h }: { src: string; x: number; y: number; w: number; h: number } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let px = $state.raw<ImageData | null>(null);
  $effect(() => {
    let current = true;
    readPixels(src, 2400).then(
      (d) => current && (px = d),
      () => {}, // the picture went away meanwhile: its next one is on its way
    );
    return () => (current = false);
  });
  $effect(() => {
    if (!canvas || !px) return;
    canvas.width = px.width;
    canvas.height = px.height;
    canvas.getContext('2d')?.putImageData(new ImageData(markPixels(px.data, clipping), px.width, px.height), 0, 0);
  });
</script>

<canvas bind:this={canvas} aria-hidden="true" style:left="{x}px" style:top="{y}px" style:width="{w}px" style:height="{h}px"></canvas>

<style>
  canvas {
    position: absolute;
    pointer-events: none;
    image-rendering: pixelated;
  }
</style>
