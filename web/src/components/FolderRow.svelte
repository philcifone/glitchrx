<!-- RX-UI: a row of a folder list, a near copy of photoRx's. -->
<script lang="ts">
  // One row of a folder list (Open and the folder picker, by DirList): an
  // icon, the name, and with `go` a chevron, for a row that leads into the
  // folder. photoRx's FolderRow, without what only its library's tree needs
  // (counts, levels, opening in place, excluding). The list around the rows
  // is a `.listcard` (depth-glitchrx.css), which draws the card and the
  // grooves.
  import Folder from '@lucide/svelte/icons/folder';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  let {
    name,
    go = false,
    title,
    label,
    onopen,
  }: {
    name: string;
    go?: boolean;
    title?: string;
    /** Read out instead of the name. */
    label?: string;
    onopen: () => void;
  } = $props();
</script>

<div class="row">
  <button class="open bare" {title} aria-label={label} onclick={onopen}>
    <span class="icon"><Folder size={20} strokeWidth={1.75} /></span>
    <span class="name">{name}</span>
    {#if go}<span class="end"><ChevronRight size={18} strokeWidth={1.75} /></span>{/if}
  </button>
</div>

<style>
  .row {
    --end-w: 40px;
    display: flex;
    align-items: stretch;
    min-height: var(--touch);
    /* The groove between this row and the one above (.listcard). */
    box-shadow: var(--groove);
  }
  /* Pressed: into the card, as long as the finger is down. */
  .row:has(.open:active) {
    background: color-mix(in srgb, var(--track) var(--track-ink), var(--plate));
    box-shadow: var(--pressed-in);
  }

  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 0 0 16px;
    text-align: left;
    color: var(--fg);
    /* Press and hold must not raise iOS's own callout or select the text. */
    -webkit-touch-callout: none;
    user-select: none;
    -webkit-user-select: none;
  }
  .icon {
    flex: none;
    display: grid;
    color: var(--accent);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .end {
    flex: none;
    width: var(--end-w);
    display: grid;
    place-items: center;
    color: var(--fg-dim);
  }
  .open:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
    border-radius: 8px;
  }

  /* With a mouse: closer rows. */
  @media (hover: hover) and (pointer: fine) {
    .row {
      --end-w: 32px;
      min-height: 40px;
    }
    .open {
      gap: 10px;
      padding-left: 12px;
    }
    .row:not(:has(.open:active)):hover {
      background: var(--fill);
    }
  }
</style>
