<!-- Over the photo when a render ran out of time: what happened, that Export
     still works, and the key to ask for the exact one. A raised card, as the
     other notices are, so its words wrap inside it on a narrow phone. -->
<script lang="ts">
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import { heavyWords } from '../lib/readout';

  let {
    message,
    exact,
    onexact,
  }: {
    /** The server's words. */
    message: string;
    /** The one that ran out of time was the exact one. */
    exact: boolean;
    onexact: () => void;
  } = $props();
  const words = $derived(heavyWords(message));
</script>

<div class="heavy" role="status">
  <span class="mark" aria-hidden="true"><TriangleAlert size={20} strokeWidth={1.75} /></span>
  <span class="text">
    <span class="title">{words.title}</span>
    {#if words.detail}<span class="detail">{words.detail}</span>{/if}
  </span>
  <button class="raised" onclick={onexact}>{exact ? 'Try again' : 'Try exact'}</button>
</div>

<style>
  .heavy {
    --under: var(--card);
    position: absolute;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    box-sizing: border-box;
    width: max-content;
    max-width: min(440px, calc(100% - 24px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 12px 12px 14px;
    border-radius: var(--radius-lg);
    background: var(--card);
    color: var(--fg);
    box-shadow: var(--raised);
    font-size: 0.9rem;
    line-height: 1.3;
  }

  .mark {
    flex: none;
    display: grid;
    color: var(--warn);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-wrap: anywhere;
  }

  .detail {
    font-size: 0.8rem;
    color: var(--fg-dim);
  }

  button {
    flex: none;
    min-height: 36px;
    padding: 0 14px;
    white-space: nowrap;
  }
</style>
