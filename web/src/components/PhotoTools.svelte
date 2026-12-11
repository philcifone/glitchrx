<script lang="ts">
  // The photo's toolbox, at the top of the step panel: crop, the zoom, and
  // the work size. They used to float over the photo, where they got in
  // the way of looking at it (Phil, 2026-11-24); here they sit with the
  // other recipe-wide settings, in a card beside the encoding's, under the
  // heading Canvas (the picture the steps run on: crop, then work size):
  // crop and zoom on top, the work size below, then More info.
  import CropIcon from '@lucide/svelte/icons/crop';
  import ZoomIn from '@lucide/svelte/icons/zoom-in';
  import ZoomOut from '@lucide/svelte/icons/zoom-out';
  import Images from '@lucide/svelte/icons/images';
  import AudioLines from '@lucide/svelte/icons/audio-lines';
  import { app } from '../lib/app.svelte';
  import { WORK_SIZES } from '../lib/canvas';
  import { percent } from '../lib/view';
  import MoreInfo from './MoreInfo.svelte';

  const g = $derived(app.geometry);
  /** Crop has the stage while it is open; the rest waits for Done. */
  const busy = $derived(!!app.cropping);
  /** A smush (0.10.0) is a picture of this canvas: it stays as it is. */
  const smushed = $derived(!!app.recipe.smush);
</script>

<div class="col">
<h3 class="section-label">Canvas</h3>
<section class="card tools" aria-label="Canvas">
  <div class="line">
  <button
    class="tool"
    class:on={!!app.recipe.crop}
    onclick={() => app.startCrop()}
    disabled={busy || smushed}
    title={smushed ? 'Smushed: unsmush to change the crop' : 'Crop: keep part of the photo, or of the result'}
    aria-label="Crop"
  >
    <CropIcon size={18} strokeWidth={1.75} />
  </button>
  <button
    class="tool zoom"
    class:on={app.zoomed}
    onclick={() => app.toggleZoom()}
    disabled={busy || !g}
    title={app.zoomed
      ? 'Back to fit (Z, or double tap)'
      : 'Zoom to 100% (Z, or double tap; pinch to zoom). Press and hold the photo for the original.'}
    aria-label={app.zoomed ? 'Zoom to fit' : 'Zoom to 100%'}
  >
    {#if app.zoomed && g}
      <ZoomOut size={18} strokeWidth={1.75} />
      <span>{percent(app.view, g)}%</span>
    {:else}
      <ZoomIn size={18} strokeWidth={1.75} />
    {/if}
  </button>
  <!-- The Pictures card (0.10.0) opens out of this button, under the row;
       the count is how many pictures the setlist holds. -->
  <button
    class="tool pictures"
    id="pictures-button"
    class:on={app.picturesOpen}
    onclick={() => app.togglePictures()}
    aria-expanded={app.picturesOpen}
    aria-controls="pictures-card"
    title="Pictures: the other pictures jams such as the vocoder use"
    aria-label="Pictures"
  >
    <Images size={18} strokeWidth={1.75} />
    {#if app.pictures.length}
      {#key app.picturesPop}
        <span class="count" class:pop={app.picturesPop > 0}>{app.pictures.length}</span>
      {/key}
    {/if}
  </button>
  <!-- The Sounds card (0.10.0) opens the same way; the two take turns. -->
  <button
    class="tool pictures"
    id="sounds-button"
    class:on={app.soundsOpen}
    onclick={() => app.toggleSounds()}
    aria-expanded={app.soundsOpen}
    aria-controls="sounds-card"
    title="Sounds: songs and recordings jams such as the vocoder can use in place of a picture"
    aria-label="Sounds"
  >
    <AudioLines size={18} strokeWidth={1.75} />
    {#if app.sounds.length}
      {#key app.soundsPop}
        <span class="count" class:pop={app.soundsPop > 0}>{app.sounds.length}</span>
      {/key}
    {/if}
  </button>
  </div>
  <!-- Work size (5b): the size the jams run on. Smaller is faster and
       exact at once, with coarser glitch texture. -->
  <div
    class="segmented work"
    role="radiogroup"
    aria-label="Work size"
    title={smushed
      ? 'Smushed: unsmush to change the work size'
      : 'The size the jams run on: smaller is faster, with coarser texture'}
  >
    {#each WORK_SIZES as ws (ws.label)}
      <button
        role="radio"
        aria-checked={(app.recipe.work_size ?? null) === ws.size}
        class:on={(app.recipe.work_size ?? null) === ws.size}
        onclick={() => app.setWorkSize(ws.size)}
        disabled={busy || smushed || (ws.size !== null && !!app.croppedSize && Math.max(app.croppedSize.w, app.croppedSize.h) <= ws.size)}
      >
        {ws.label}
      </button>
    {/each}
  </div>
  {#if smushed}
    <p class="dim fixed">Smushed: the canvas stays as it is{app.recipe.smush?.jams.length ? ' until you unsmush' : ''}.</p>
  {/if}
  <MoreInfo>
    The work size is the size the jams run on. Smaller sizes render faster and coarsen the glitch; Full gives the finest
    texture. Compare a few before exporting.
  </MoreInfo>
</section>
</div>

<style>
  .fixed {
    margin: 6px 2px 0;
    font-size: 0.78rem;
  }

  .card {
    background: var(--card);
    border-radius: var(--radius-lg);
    padding: 10px 12px;
  }

  /* Crop and zoom on top; the work size below, the card's width. */
  .tools {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 8px;
    padding: 10px;
  }

  /* Four round buttons since Sounds (0.10.0): on a narrow phone they
     wrap rather than run out of the card. */
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
  }

  .tool {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 36px; /* as tall as the encoding menu beside it */
    min-width: 40px;
    justify-content: center;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 0.9rem;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  .tool :global(svg) {
    color: var(--accent);
    flex: none;
  }

  /* On: the photo is cropped, or zoomed in. */
  .tool.on {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .work {
    display: flex;
  }

  .pictures {
    position: relative;
  }

  /* The count of pictures, on the button's shoulder. */
  .count {
    position: absolute;
    top: -3px;
    right: -4px;
    min-width: 16px;
    height: 16px;
    border-radius: 8px;
    padding: 0 4px;
    background: var(--accent);
    color: var(--accent-fg);
    font-size: 10.5px;
    line-height: 16px;
    font-weight: 600;
    text-align: center;
  }

  /* A picture added while the card is folded: a small pop. */
  .count.pop {
    animation: pop 0.36s cubic-bezier(0.32, 0.72, 0, 1);
  }

  @keyframes pop {
    40% {
      transform: scale(1.35);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .count.pop {
      animation: none;
    }
  }

  .work button {
    flex: 1;
    min-width: 0;
    padding-left: 2px;
    padding-right: 2px;
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }
</style>
