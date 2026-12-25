<!-- RX-UI: the bottom bar's line, copied from photoRx, with this app's label. -->
<!-- The bottom bar's line: a chevron at its left end, then the photo's
     facts. The chevron opens the bar, and so does a tap anywhere on the
     line; the keyboard has I.

     The chevron flips with `--lift` (0 closed, 1 open), set by whatever
     moves the line. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';

  interface Props {
    open: boolean;
    ontoggle: () => void;
    /** The id of what it opens, while that is on the page. */
    controls?: string;
    /** On a desktop: facts before the chevron, which then stands
     *  where the jams' panel (`--panel-w`) begins, under what it opens. */
    lead?: Snippet;
    children?: Snippet;
  }
  let { open, ontoggle, controls, lead, children }: Props = $props();

  /** Not on the line's buttons, nor at the end of selecting its text. */
  function tap(e: MouseEvent) {
    if ((e.target as HTMLElement).closest('button') || getSelection()?.toString()) return;
    ontoggle();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="line" onclick={tap}>
  {#if lead}<div class="lead">{@render lead()}</div>{/if}
  <button
    class="opener"
    aria-label="What the last render did (I)"
    title="What the last render did (I)"
    aria-expanded={open}
    aria-controls={controls}
    onclick={ontoggle}
  >
    <ChevronUp size={20} strokeWidth={1.75} />
  </button>
  {@render children?.()}
</div>

<style>
  .line,
  .lead {
    display: flex;
    align-items: center;
    gap: 14px;
    white-space: nowrap;
    overflow: hidden;
  }
  .line {
    box-sizing: border-box;
    min-height: 30px;
    padding: 6px var(--pad);
    padding-bottom: var(--line-foot, max(6px, env(safe-area-inset-bottom)));
    border-top: var(--hairline);
    color: var(--fg-dim);
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
  }
  .lead {
    width: calc(100% + 2 * var(--pad) - var(--panel-w, 380px) - 14px);
  }

  /* Only the name and messages give way. */
  .line > :global(*),
  .lead > :global(*) {
    flex: none;
  }
  .line > :global(.name),
  .line > :global(.message),
  .lead > :global(.name),
  .lead > :global(.message) {
    flex: 0 1 auto;
  }

  /* As wide as a fingertip, and as tall as the bar, whose height it must
     not change. Its size is held against the app's button style. */
  .line .opener {
    align-self: stretch;
    display: grid;
    place-items: center;
    width: 44px;
    min-height: 0;
    height: 18px;
    padding: 0;
    margin: 0 -14px 0 -12px;
    background: none;
    box-shadow: none;
    color: var(--accent);
    position: relative;
  }
  .opener::after {
    content: '';
    position: absolute;
    inset: -6px 0 calc(-1 * max(6px, env(safe-area-inset-bottom)));
  }
  .opener :global(svg) {
    transform: scaleY(calc(1 - 2 * var(--lift, 0)));
  }
</style>
