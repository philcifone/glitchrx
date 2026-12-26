<!-- RX-UI: the saved-file notice, also in photoRx, drifted. -->
<!-- Where a download went, in the desktop app (D-102; photoRx 0.14.0's
     D-74, copied with its wording): a short notice at the bottom of the
     window with the file's name and folder, and Show in folder. It leaves
     after a few seconds, or stays while the pointer is on it. -->
<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import XMark from 'rx-ui/XMark.svelte';
  import { delivery } from '../lib/saved.svelte';

  const STAY_MS = 6000;
  let hovering = $state(false);

  // Each new notice starts the clock again; hovering holds it.
  $effect(() => {
    const n = delivery.notice;
    if (!n || hovering) return;
    const t = setTimeout(
      () => {
        if (delivery.notice?.n === n.n) delivery.dismiss();
      },
      n.kind === 'failed' ? STAY_MS * 2 : STAY_MS,
    );
    return () => clearTimeout(t);
  });
</script>

{#if delivery.notice}
  {@const n = delivery.notice}
  <div
    class="notice"
    class:failed={n.kind === 'failed'}
    role="status"
    aria-live="polite"
    onpointerenter={() => (hovering = true)}
    onpointerleave={() => (hovering = false)}
  >
    <span class="mark" aria-hidden="true">
      {#if n.kind === 'saved'}
        <CircleCheck size={20} strokeWidth={1.75} />
      {:else}
        <TriangleAlert size={20} strokeWidth={1.75} />
      {/if}
    </span>
    <span class="text">
      <span>
        {#if n.kind === 'saved'}Saved <code class="name">{n.name}</code>
        {:else}Could not save{n.name ? ` ${n.name}` : ''}{/if}
      </span>
      <span class="dim small">{n.detail}</span>
    </span>
    {#if n.path}
      <button class="plain action" onclick={() => n.path && delivery.showInFolder(n.path)}>
        <FolderOpen size={17} strokeWidth={1.75} />Show in folder
      </button>
    {/if}
    <button class="icon-btn flat close" onclick={() => delivery.dismiss()} aria-label="Close" title="Close">
      <XMark size={17} />
    </button>
  </div>
{/if}

<style>
  .notice {
    position: fixed;
    left: 50%;
    bottom: calc(16px + env(safe-area-inset-bottom));
    transform: translateX(-50%);
    z-index: 60;
    width: min(560px, calc(100vw - 24px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 6px 8px 14px;
    border-radius: var(--radius-window);
    background: var(--card);
    color: var(--fg);
    box-shadow: var(--raised);
    animation: rise 0.18s ease-out;
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
  }

  .mark {
    flex: none;
    display: grid;
    color: var(--accent);
  }

  .failed .mark {
    color: var(--danger);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.3;
  }

  .name,
  .small {
    overflow-wrap: anywhere;
  }

  .small {
    font-size: 0.8rem;
  }

  .action {
    flex: none;
    gap: 6px;
    color: var(--accent);
  }

  .close {
    flex: none;
    color: var(--fg-dim);
  }

  @media (prefers-reduced-motion: reduce) {
    .notice {
      animation: none;
    }
  }
</style>
