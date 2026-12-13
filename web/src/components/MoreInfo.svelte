<script lang="ts">
  // "More info" under a card's controls (Phil, 2026-11-26): tap to show a
  // short note inside the card, tap again to hide it. Each card has its
  // own, so the two side by side open independently. Replaces an (i)
  // button whose note appeared under both cards.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import type { Snippet } from 'svelte';

  // `aside`: a control on the same line, at the right (a jam's Shake).
  let { children, aside }: { children: Snippet; aside?: Snippet } = $props();
  let open = $state(false);
</script>

{#snippet toggle()}
  <button class="more" onclick={() => (open = !open)} aria-expanded={open}>
    More info
    {#if open}<ChevronUp size={14} strokeWidth={1.75} />{:else}<ChevronDown size={14} strokeWidth={1.75} />{/if}
  </button>
{/snippet}
{#if aside}
  <div class="row">{@render toggle()}{@render aside()}</div>
{:else}
  {@render toggle()}
{/if}
{#if open}
  <p class="note">{@render children()}</p>
{/if}

<style>
  .more {
    align-self: flex-start;
    gap: 4px;
    min-height: 28px;
    padding: 2px 4px;
    background: none;
    color: var(--accent);
    font-size: 0.8rem;
    font-weight: 500;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .more:hover:not(:disabled) {
    background: none;
  }

  .note {
    margin: 0 4px 2px;
    font-size: 0.8rem;
    color: var(--fg-dim);
  }

  /* Parameter and value names in an effect's write-up. */
  .note :global(code) {
    font-family: var(--font-mono);
    font-size: calc(0.95em * var(--mono-scale));
    color: var(--fg);
  }

  /* Where an effect comes from, and the picked mode's note, each on a
     line of its own. */
  .note :global(.from),
  .note :global(.picked) {
    display: block;
    margin-top: 4px;
  }
</style>
