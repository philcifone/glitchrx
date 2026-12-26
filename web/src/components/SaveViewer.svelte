<!-- RX-UI: saving a file on a phone, a near copy of photoRx's. -->
<script lang="ts">
  // The save viewer (D-92). Over plain HTTP a phone has no share sheet
  // (browsers offer it only on HTTPS), and a download opens the file in
  // place, leaving only a swipe back to return. So the export opens here
  // instead, full screen, as in iOS Quick Look: press and hold the picture
  // to save it to Photos (the browser saves the file it loaded, the full
  // export), or Download file for Files. The X, or Escape, comes back.
  //
  // A native <dialog> shown modally: it covers everything in the top layer,
  // keeps focus inside, closes on Escape and hands focus back to the Save
  // button.
  import XMark from 'rx-ui/XMark.svelte';
  import Download from '@lucide/svelte/icons/download';
  import { app } from '../lib/app.svelte';
  import * as api from '../lib/api';
  import { delivery } from '../lib/saved.svelte';

  let dialog: HTMLDialogElement;
  /** Loading, shown, or why not: too much for the browser, or expired. */
  let status = $state<'loading' | 'shown' | 'failed' | 'expired'>('loading');
  const link = $derived(app.viewing);
  /** A DNG is for a raw editor, not for Photos: a browser that draws one
   *  shows only its small preview inside, so the viewer offers just the
   *  download (Phil, 2026-12-05). */
  const fileOnly = $derived(!!link && /\.dng$/i.test(link.name));

  $effect(() => {
    if (link && !dialog.open) {
      status = 'loading';
      dialog.showModal();
    } else if (!link && dialog.open) {
      dialog.close();
    }
  });

  async function download() {
    if (!link) return;
    if (!app.desktop) api.follow(link);
    else if (!(await delivery.save(link))) return;
    app.taken();
  }

  /** The picture did not show: gone from the server, too large, or a format
   *  this browser does not draw (TIFF outside Safari). */
  async function failed() {
    const url = link?.url;
    if (!url) return;
    try {
      // A link lives ten minutes; after that the server has let it go.
      const res = await fetch(url, { method: 'HEAD' });
      status = res.status === 404 ? 'expired' : 'failed';
    } catch {
      status = 'failed';
    }
    if (status === 'expired') app.ready = null;
  }
</script>

<dialog class="viewer" bind:this={dialog} aria-label={link?.name ?? 'Export'} onclose={() => (app.viewing = null)}>
  {#if link}
    <header>
      <button class="icon-btn flat" onclick={() => dialog.close()} title="Close" aria-label="Close">
        <XMark />
      </button>
      <span class="name">{link.name}</span>
    </header>

    <div class="stage">
      {#if fileOnly}
        <p class="note">A DNG, for Lightroom or darktable: download the file.</p>
      {:else if status !== 'expired'}
        <img
          src={link.url}
          alt={link.name}
          class:shown={status === 'shown'}
          onload={() => {
            status = 'shown';
            // Holding it to save it to Photos is the browser's own menu,
            // which a page never hears of: seen counts as saved.
            app.taken();
          }}
          onerror={failed}
        />
      {/if}
      {#if fileOnly}
        <!-- No picture to wait for. -->
      {:else if status === 'loading'}
        <span class="spinner" role="status" aria-label="Loading"></span>
      {:else if status === 'failed'}
        <p class="note">This browser can't show it here: too large, or a format it does not draw. Download the file instead.</p>
      {:else if status === 'expired'}
        <p class="note">This file is no longer on the server. Export it again.</p>
      {/if}
    </div>

    <footer>
      {#if status === 'shown' && !fileOnly}
        <p class="hint">Press and hold the picture to save it to Photos.</p>
      {/if}
      {#if status !== 'expired'}
        <button class="button" onclick={download}>
          <Download size={18} strokeWidth={1.75} />
          Download file
        </button>
      {/if}
    </footer>
  {/if}
</dialog>

<style>
  /* Full screen, edge to edge: a picture viewer, not a card. */
  .viewer {
    width: 100vw;
    height: 100dvh;
    max-width: none;
    max-height: none;
    margin: 0;
    border-radius: 0;
    box-shadow: none;
    --under: var(--bg);
    background: var(--bg);
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom)
      env(safe-area-inset-left);
  }

  .viewer[open] {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
  }

  header {
    display: grid;
    grid-template-columns: var(--touch, 44px) minmax(0, 1fr) var(--touch, 44px);
    align-items: center;
    padding: 6px 8px;
  }

  .name {
    text-align: center;
    font-size: 0.9rem;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .stage {
    position: relative;
    display: grid;
    place-items: center;
    min-height: 0;
    padding: 8px 12px;
  }

  img {
    grid-area: 1 / 1;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    opacity: 0;
    transition: opacity 0.2s ease;
    /* The system's press-and-hold menu (Save to Photos) must work here,
       whatever the app's other elements say. */
    -webkit-touch-callout: default;
    -webkit-user-select: auto;
    user-select: auto;
  }

  img.shown {
    opacity: 1;
  }

  .spinner,
  .note {
    grid-area: 1 / 1;
  }

  .spinner {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 2.5px solid var(--fill-strong);
    border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }

  .note {
    margin: 0;
    max-width: 22em;
    text-align: center;
    color: var(--fg-dim);
  }

  footer {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 8px 16px 16px;
  }

  .hint {
    margin: 0;
    font-size: 0.85rem;
    color: var(--fg-dim);
    text-align: center;
  }

  footer button {
    gap: 8px;
  }

  footer button :global(svg) {
    color: var(--accent);
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation: none;
    }
  }
</style>
