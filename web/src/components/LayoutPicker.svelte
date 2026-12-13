<script lang="ts">
  // The pixel layout picker (0.10.0): Normal, BMP or Planar as a segmented
  // control, and BMP's options (8-bit, and with it Unsorted; padding) as
  // pills under it. The Source card's Layout tab sets the setlist's; a
  // jam's Toolbox sets its own, with a
  // Setlist segment first that follows the setlist's (`inherit`).
  import { LAYOUT_CHOICES, layoutLabel, layoutName, parseLayout } from '../lib/layout';

  let {
    value,
    inherit,
    label,
    onchange,
  }: {
    /** The layout set here, or null to follow the setlist's. */
    value: string | null;
    /** The setlist's layout: given, the picker offers to follow it. */
    inherit?: string;
    /** The id of the element naming the control. */
    label: string;
    onchange: (layout: string | null) => void;
  } = $props();

  const own = $derived(value ? parseLayout(value) : null);
  // A new choice starts from what applies now (a jam following a BMP
  // setlist keeps its options when it switches to BMP of its own).
  const now = $derived(own ?? parseLayout(inherit));
</script>

<div class="segmented" role="radiogroup" aria-labelledby={label}>
  {#if inherit !== undefined}
    <button
      role="radio"
      aria-checked={!own}
      class:on={!own}
      onclick={() => onchange(null)}
      title="Follow the setlist's pixel layout ({layoutLabel(inherit)})"
    >
      Setlist
    </button>
  {/if}
  {#each LAYOUT_CHOICES as [b, name, title] (b)}
    <button
      role="radio"
      aria-checked={own?.base === b || (inherit === undefined && now.base === b)}
      class:on={own?.base === b || (inherit === undefined && now.base === b)}
      onclick={() => onchange(layoutName({ ...now, base: b }))}
      {title}
    >
      {name}
    </button>
  {/each}
</div>
{#if (own ?? (inherit === undefined ? now : null))?.base === 'bmp'}
  <div class="bmp" role="group" aria-label="BMP options">
    <button
      class="chip"
      class:on={now.palette}
      aria-pressed={now.palette}
      onclick={() => onchange(layoutName({ ...now, palette: !now.palette }))}
      title="8-bit: the picture in 256 colors, one byte a pixel; bending changes which color a pixel points to"
      aria-label="8-bit palette"
    >
      8-bit
    </button>
    {#if now.palette}
      <button
        class="chip"
        class:on={now.unsorted}
        aria-pressed={now.unsorted}
        onclick={() => onchange(layoutName({ ...now, unsorted: !now.unsorted }))}
        title="Unsorted: the 256 colors in the order they were found, not dark to light; a bend jumps a pixel to any color, and the picture breaks into speckle"
        aria-label="Unsorted palette"
      >
        Unsorted
      </button>
    {/if}
    <button
      class="chip"
      class:on={now.padding}
      aria-pressed={now.padding}
      onclick={() => onchange(layoutName({ ...now, padding: !now.padding }))}
      title="Row padding: each row filled out to a multiple of 4 bytes, as BMP files have it; the colors drift from row to row"
      aria-label="Row padding"
    >
      Padding
    </button>
  </div>
{/if}

<style>
  .segmented {
    display: flex;
  }

  .segmented button {
    flex: 1;
    min-width: 0;
    padding-left: 2px;
    padding-right: 2px;
    font-size: 0.85rem;
  }

  /* BMP's options: pills that light up when on. */
  .bmp {
    display: flex;
    gap: 6px;
  }

  .chip {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    padding: 4px 8px;
    border-radius: 999px;
    font-size: 0.82rem;
    font-weight: 400;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chip.on,
  .chip.on:hover:not(:disabled) {
    background: var(--accent-soft);
    color: var(--accent);
  }
</style>
