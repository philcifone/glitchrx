<!-- RX-UI: the folder picker, copied in all three apps. -->
<script lang="ts">
  // Pick a folder on the server (SPEC 4c): for the library, the export
  // folder and Save As. Folders only, inside a place it may open: home,
  // and the folders in config's `browse` (D-101, from photoRx's D-76),
  // shown as a segmented control when there is more than one. `pick`
  // resolves with the chosen folder (relative to home, "" for home itself,
  // or in full in another place), or null if cancelled.
  //
  // In the desktop app's own window, `pick` opens the system's folder
  // dialog instead, which goes anywhere.
  //
  // New folder (D-65) makes one inside the folder shown and opens it; only
  // when asked, the app never makes folders by itself.
  import XMark from 'rx-ui/XMark.svelte';
  import FolderPlus from '@lucide/svelte/icons/folder-plus';
  import DirList from './DirList.svelte';
  import { working } from '../lib/work.svelte';
  import { app } from '../lib/app.svelte';
  import { shownFolder } from '../lib/folders';
  import * as api from '../lib/api';
  import type { FolderListing } from '../lib/types';

  let dialog: HTMLDialogElement;
  let title = $state('Choose a folder');
  let listing = $state<FolderListing | null>(null);
  let error = $state<string | null>(null);
  let resolve: ((path: string | null) => void) | null = null;
  /** The New folder row: its name while open, null when closed. */
  let newName = $state<string | null>(null);
  let newError = $state<string | null>(null);
  let nameInput = $state<HTMLInputElement>();

  /** Show the picker at `start` (or home). */
  export function pick(heading: string, start: string | null): Promise<string | null> {
    if (app.desktop) return api.desktopFolder(heading, start, app.config?.home ?? null).catch(() => null);
    title = heading;
    listing = null;
    dialog.showModal();
    void go(start ?? '', true);
    return new Promise((r) => (resolve = r));
  }

  async function go(path: string, fallBack = false) {
    newName = null;
    try {
      listing = await working(api.folders(path));
      error = null;
    } catch (e) {
      // A remembered folder that has gone: start from home instead.
      if (fallBack && path) return go('');
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function startNew() {
    newName = '';
    newError = null;
    // After the row renders.
    queueMicrotask(() => nameInput?.focus());
  }

  let making = $state(false);

  async function makeFolder(e: SubmitEvent) {
    e.preventDefault();
    if (!listing || !newName?.trim() || making) return;
    making = true;
    try {
      listing = await api.newFolder(listing.path, newName.trim());
      newName = null;
    } catch (err) {
      newError = err instanceof Error ? err.message : String(err);
    } finally {
      making = false;
    }
  }

  function finish(path: string | null) {
    resolve?.(path);
    resolve = null;
    dialog.close();
  }

  /** The way down from the top of this place to the folder shown. */
  const crumbs = $derived.by(() => {
    if (!listing) return [];
    const root = listing.root;
    const below = listing.path.slice(root.length).replace(/^\//, '');
    const parts = below ? below.split('/') : [];
    const join = (n: number) => {
      const tail = parts.slice(0, n).join('/');
      return root ? `${root}/${tail}` : tail;
    };
    return parts.map((name, i) => ({ name, path: join(i + 1) }));
  });

  /** The place shown: its name for the first crumb. */
  const place = $derived(listing?.places.find((p) => p.path === listing?.root));
</script>

<dialog bind:this={dialog} aria-labelledby="folder-title" onclose={() => finish(null)}>
  <!-- A press here leaves the cursor in the New folder field: losing it puts
       the keyboard away, and the window, growing back, would take the buttons
       out from under the finger. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="window-head lip" onmousedown={(e) => e.preventDefault()}>
    <button class="icon-btn flat" onclick={() => finish(null)} title="Cancel" aria-label="Cancel"><XMark /></button>
    <h2 id="folder-title">{title}</h2>
    <button class="button primary" onclick={() => finish(listing?.path ?? null)} disabled={!listing}>Choose</button>
  </div>
  <div class="body scroll-well">
    {#if listing && listing.places.length > 1}
      <!-- Home and the folders listed in config's browse (D-101). -->
      <div class="segmented places" role="radiogroup" aria-label="Place">
        {#each listing.places as p (p.path)}
          <button role="radio" aria-checked={p.path === listing.root} class:on={p.path === listing.root} onclick={() => go(p.path)}>{p.name}</button>
        {/each}
      </div>
    {/if}
    <nav class="crumbs" aria-label="Folder">
      <button class="link" onclick={() => go(listing?.root ?? '')}>{place?.name ?? 'Home'}</button>
      {#each crumbs as c (c.path)}
        <span class="dim">/</span>
        <button class="link" onclick={() => go(c.path)}>{c.name}</button>
      {/each}
    </nav>
    {#if error}
      <p class="err">{error}</p>
    {:else if listing}
      <DirList dirs={listing.dirs} parent={listing.parent} ongo={go} />
      {#if !listing.dirs.length}<p class="dim small">No folders inside this one.</p>{/if}
      {#if newName === null}
        <button class="link new" onclick={startNew}>
          <FolderPlus size={18} strokeWidth={1.75} /> New folder
        </button>
      {:else}
        <form class="new-row" onsubmit={makeFolder}>
          <input
            type="text"
            bind:this={nameInput}
            bind:value={newName}
            placeholder="Folder name"
            aria-label="New folder name"
            autocapitalize="off"
            autocomplete="off"
            spellcheck="false"
            onkeydown={(e) => e.key === 'Escape' && (e.stopPropagation(), e.preventDefault(), (newName = null))}
          />
          <button type="button" class="icon-btn flat" onclick={() => (newName = null)} title="Cancel" aria-label="Cancel"><XMark /></button>
          <button type="submit" class="button primary" class:busy={making} disabled={!newName.trim() || making}>Make{#if making}<i class="run"></i>{/if}</button>
        </form>
        {#if newError}<p class="err small">{newError}</p>{/if}
      {/if}
      <p class="dim small">Choose takes the folder you are in: {shownFolder(listing.path)}</p>
    {/if}
  </div>
</dialog>

<style>
  .places {
    margin-bottom: 8px;
    max-width: 100%;
    overflow-x: auto;
  }

  .body {
    padding: var(--pad);
    overflow-y: auto;
    max-height: calc(100dvh - 120px);
  }

  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px;
    margin-bottom: 10px;
    font-size: 0.9rem;
  }

  .link {
    background: none;
    padding: 2px 6px;
    min-height: 30px;
    color: var(--accent);
  }

  .small {
    font-size: 0.85rem;
    margin: 10px 0 0;
  }

  .new {
    margin-top: 6px;
    gap: 6px;
  }

  .new-row {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }

  .new-row input {
    flex: 1;
    min-width: 0;
  }

  .err {
    color: var(--danger);
  }
</style>
