<script lang="ts">
  // A jam card's Toolbox: the sections that say how and where a jam
  // applies (encoding and channels, placement, and blend: opacity and
  // mask), folded under one heading so the card shows the jam's own
  // settings first. The fold came from photoRx 0.10.0's step cards, where
  // it holds opacity and mask only (Phil, 2026-12-05: the cards took too
  // much room); glitchRx's holds placement and encoding too (Phil,
  // 2026-12-06).
  //
  // Closed unless opened, and open while `held` (its mask is being edited
  // on the stage). Open state is per jam and view state only, kept by the
  // app so it survives the cards being rebuilt. The heading is always
  // green and says what it holds; a dot (the changed-tab dot) shows when
  // something inside differs from a new jam's, so a closed Toolbox says
  // whether it is worth opening (photoRx 0.17.0, Phil, 2026-12-19).
  import type { Snippet } from 'svelte';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ToolboxIcon from '@lucide/svelte/icons/toolbox';
  import { app } from '../lib/app.svelte';

  let {
    uid,
    set,
    held,
    tag,
    holds,
    children,
  }: {
    /** A word after the heading, as "group" on a group's Toolbox. */
    tag?: string;
    /** What it holds, after the heading ("opacity, masks"). */
    holds: string;
    uid: string;
    /** Something inside differs from a new jam's. */
    set: boolean;
    /** Kept open (and the toggle disabled), as while the mask is edited. */
    held: boolean;
    children: Snippet;
  } = $props();

  const open = $derived(!!app.toolboxOpen[uid] || held);
</script>

<section class="toolbox" aria-label="Toolbox">
  <button class="head" onclick={() => app.toggleToolbox(uid)} aria-expanded={open} disabled={held}>
    <ToolboxIcon size={16} strokeWidth={1.75} />
    <!-- One run of text, so on a phone it wraps between any two words
         rather than being cut off or dropping the whole list a line. -->
    <span class="words">
      <span class="section-label">Toolbox</span>
      {#if tag}<span class="section-label tag">·&nbsp;{tag}</span>{/if}
      <span class="section-label tag">·&nbsp;{holds}</span>
    </span>
    {#if set}<span class="dot" aria-label="in use"></span>{/if}
    <span class="grow"></span>
    <span class="chev" class:open><ChevronDown size={16} strokeWidth={1.75} /></span>
  </button>
  {#if open}{@render children()}{/if}
</section>

<style>
  /* Its sections bring their own hairlines and padding; shut, it is one
     quiet row. */
  .toolbox {
    border-top: var(--hairline);
    padding-top: 6px;
    display: flex;
    flex-direction: column;
  }

  /* The heading is the toggle: the whole row takes the tap. The space
     under it is the same open or shut, so the line below never moves. */
  .head {
    margin-bottom: 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 2px;
    background: none;
    color: var(--accent);
    border-radius: var(--radius-sm, 8px);
    text-align: left;
  }

  /* The icon keeps its size however long the words. */
  .head > :global(svg) {
    flex: none;
  }

  .words {
    flex: 0 1 auto;
    min-width: 0;
  }

  /* In use: the changed-tab dot (as on a tab's label). */
  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  /* Hover only where there is a mouse: iOS keeps a tapped element
     "hovered" until the next tap elsewhere, which left it lit. */
  @media (hover: hover) {
    .head:hover:not(:disabled) {
      background: none;
      filter: brightness(1.1);
    }
  }

  .head:disabled {
    opacity: 1;
    cursor: default;
  }

  .head .section-label {
    color: inherit;
  }

  .head .tag {
    opacity: 0.75;
  }

  .grow {
    flex: 1;
  }

  .chev {
    display: inline-flex;
    transition: transform 0.15s ease;
  }

  .chev.open {
    transform: rotate(180deg);
  }

  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
</style>
