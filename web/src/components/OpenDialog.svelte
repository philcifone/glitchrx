<script lang="ts">
  // Open a photo or a project: upload from this device, or browse the
  // server's library (the folder chosen in Settings, or --root).
  //
  // The same dialog adds a picture to the Pictures card (0.10.0), titled
  // Add Picture: no Open .glrx, projects and raws greyed out, and picking
  // adds a picture rather than replacing the open photo. It opens when
  // something asks for a picture (app.pictureAsk).
  import X from '@lucide/svelte/icons/x';
  import Upload from '@lucide/svelte/icons/upload';
  import FileArchive from '@lucide/svelte/icons/file-archive';
  import DirList from './DirList.svelte';
  import { app } from '../lib/app.svelte';
  import * as api from '../lib/api';
  import { rawKind } from '../lib/raw';
  import type { Listing } from '../lib/types';
  import { fadeIn } from '../lib/fade';
  import { working } from '../lib/work.svelte';
  import { columnsFor, visibleRows } from '../lib/virtual';

  let dialog: HTMLDialogElement;
  let fileInput: HTMLInputElement;
  let projectInput: HTMLInputElement;
  let listing = $state<Listing | null>(null);
  let browseError = $state<string | null>(null);

  /** The library the listing came from; a new one (Settings) starts over. */
  let listedRoot: string | null = null;

  /** Adding a picture (and for which jam, if one asked) rather than opening. */
  let picture = $state<{ forStep?: string } | null>(null);

  $effect(() => {
    const ask = app.pictureAsk;
    if (!ask) return;
    picture = ask;
    app.pictureAsk = null;
    if (dialog.open) return;
    dialog.showModal();
    list();
  });

  export function show(): void {
    picture = null;
    dialog.showModal();
    list();
  }

  function list(): void {
    const root = app.config?.root_name ?? null;
    if (app.config?.browse && (!listing || listedRoot !== root)) {
      listedRoot = root;
      void go('');
    }
  }

  async function go(path: string) {
    try {
      listing = await working(api.browse(path));
      browseError = null;
    } catch (e) {
      browseError = e instanceof Error ? e.message : String(e);
    }
  }

  function pickFile(input: HTMLInputElement) {
    const f = input.files?.[0];
    if (!f) return;
    dialog.close();
    if (picture) void app.addPictureFile(f, picture.forStep);
    else void app.openFile(f);
    input.value = '';
  }

  const isProject = (name: string) => /\.glrx$/i.test(name);

  function openPath(path: string) {
    dialog.close();
    if (picture) void app.addPicturePath(path, picture.forStep);
    else void app.openPath(path);
  }

  /** What cannot be a picture: projects, and raws (not developed for pictures). */
  const notPicture = (name: string) => isProject(name) || !!rawKind(name);

  const crumbs = $derived.by(() => {
    if (!listing) return [];
    const parts = listing.path ? listing.path.split('/') : [];
    return parts.map((name, i) => ({ name, path: parts.slice(0, i + 1).join('/') }));
  });

  const mb = (n: number) => `${(n / (1 << 20)).toFixed(1)} MB`;

  // The file grid draws only the rows in view (0.10.1, as photoRx's grid
  // does): a box as tall as every row, and in it the visible rows moved
  // down to where they belong. A row scrolled away takes its images with
  // it, and the browser drops their requests, so what is on screen is
  // made first.
  const CELL_MIN = 120; // px, as the grid's minmax()
  const GAP = 12; // px, as the grid's gap
  const OVERSCAN = 2; // rows drawn past each edge

  /** The dialog's scrolling body, and the file grid's box in it. */
  let scroller = $state<HTMLDivElement>();
  let box = $state<HTMLDivElement>();
  let scrollTop = $state(0);
  let viewHeight = $state(0);
  /** The box's top, from the top of the body's content. */
  let boxTop = $state(0);
  let boxWidth = $state(0);
  /** One row's height with its gap, once a row is drawn to measure. */
  let rowHeight = $state(0);

  const files = $derived(listing?.files ?? []);
  const cols = $derived(columnsFor(boxWidth, CELL_MIN, GAP));
  const rows = $derived(Math.ceil(files.length / cols));
  // Until a row is measured: a 4:3 thumbnail, the gap, and the name.
  const estimate = $derived(((boxWidth - (cols - 1) * GAP) / cols) * 0.75 + 6 + 18 + GAP);
  const rowH = $derived(rowHeight || estimate);
  const range = $derived(visibleRows(scrollTop - boxTop, viewHeight, rowH, rows, OVERSCAN));
  const shown = $derived(files.slice(range.start * cols, range.end * cols));

  function measure(): void {
    if (!scroller || !box) return;
    scrollTop = scroller.scrollTop;
    viewHeight = scroller.clientHeight;
    boxWidth = box.clientWidth;
    boxTop = box.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    const first = box.querySelector('li');
    if (first) {
      const h = first.getBoundingClientRect().height + GAP;
      if (Math.abs(h - rowHeight) > 0.5) rowHeight = h;
    }
  }

  // Follow the scroll and any change of size (the dialog, the window, the
  // folders above the grid).
  $effect(() => {
    const el = scroller;
    if (!el || !box) return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    ro.observe(box);
    const onScroll = () => (scrollTop = el.scrollTop);
    el.addEventListener('scroll', onScroll, { passive: true });
    measure();
    return () => {
      ro.disconnect();
      el.removeEventListener('scroll', onScroll);
    };
  });

  // A new folder or newly drawn rows: measure again.
  $effect(() => {
    void shown;
    void listing;
    measure();
  });
</script>

<dialog bind:this={dialog} aria-labelledby="open-title">
  <div class="head">
    <h2 id="open-title">{picture ? 'Add Picture' : 'Open'}</h2>
    <button class="icon" onclick={() => dialog.close()} title="Cancel" aria-label="Cancel"><X size={20} strokeWidth={1.75} /></button>
  </div>

  <div class="body" bind:this={scroller}>
    <section>
      <input bind:this={fileInput} type="file" accept={picture ? 'image/jpeg,image/png,image/tiff,image/bmp,.jpg,.jpeg,.png,.tif,.tiff,.bmp' : 'image/jpeg,image/png,image/tiff,image/bmp,image/x-adobe-dng,image/x-fuji-raf,image/x-canon-cr2,.jpg,.jpeg,.png,.tif,.tiff,.bmp,.raf,.cr2,.dng'} class="visually-hidden" onchange={() => pickFile(fileInput)} tabindex="-1" />
      <!-- No accept filter: iOS knows no file type for .glrx and would grey
           projects out. The photo button keeps its filter, which is what
           makes iOS hand over a JPEG for a HEIC photo. The server checks
           what is picked. -->
      <input bind:this={projectInput} type="file" class="visually-hidden" onchange={() => pickFile(projectInput)} tabindex="-1" />
      <div class="pick" class:one={!!picture}>
        <!-- Two equal buttons, neither the obvious default (Phil, 2026-11-25):
             a project picked under the photo button is greyed out by iOS. -->
        <button onclick={() => fileInput.click()} title="A photo from this device: JPEG, PNG, TIFF, BMP, or a raw (RAF, CR2, DNG)">
          <Upload size={18} strokeWidth={1.75} /> From Device
        </button>
        {#if !picture}
          <button onclick={() => projectInput.click()} title="A .glrx project: the original, its jams and a preview">
            <FileArchive size={18} strokeWidth={1.75} /> Open .glrx
          </button>
        {/if}
      </div>
      {#if picture}
        <p class="dim small">Sent to this glitchrx server only. A JPEG, PNG or TIFF for jams that use a second picture; the open photo stays as it is.</p>
      {:else}
        <p class="dim small">Sent to this glitchrx server only. A photo (JPEG, PNG, TIFF, BMP, or a raw: RAF, CR2, DNG), or a .glrx project to carry on with.</p>
      {/if}
    </section>

    {#if app.config?.browse}
      <section class="browse">
        <nav class="crumbs" aria-label="Folder">
          <button class="link" onclick={() => go('')}>{app.config.root_name ?? 'root'}</button>
          {#each crumbs as c (c.path)}
            <span class="dim">/</span>
            <button class="link" onclick={() => go(c.path)}>{c.name}</button>
          {/each}
        </nav>
        {#if browseError}
          <p class="err">{browseError}</p>
        {:else if listing}
          <DirList dirs={listing.dirs} parent={listing.parent} ongo={go} />
          {#if files.length}
            <div class="files-box" bind:this={box} style:height="{Math.max(0, rows * rowH - GAP)}px">
            <ul class="files" style:grid-template-columns="repeat({cols}, minmax(0, 1fr))" style:transform="translateY({range.start * rowH}px)">
              {#each shown as f (f.path)}
                <li>
                  <button
                    onclick={() => openPath(f.path)}
                    title="{f.name}, {mb(f.size)}"
                    disabled={!!picture && notPicture(f.name)}
                  >
                    <!-- A thumbnail still being made gets a sheen (lib/fade.ts). -->
                    <span class="thumb"><img src={api.thumbUrl(f.path, f.v)} alt="" loading="lazy" decoding="async" use:fadeIn /></span>
                    {#if isProject(f.name)}<span class="badge">Project</span>{:else if rawKind(f.name)}<span class="badge">{rawKind(f.name)}</span>{/if}
                    <span>{f.name}</span>
                  </button>
                </li>
              {/each}
            </ul>
            </div>
          {:else}
            <p class="dim">No photos or projects in this folder.</p>
          {/if}
        {/if}
      </section>
    {:else}
      <p class="dim small">
        To open photos stored on the server, choose a library folder in Settings{app.config?.settings ? '' : ' (or start it with --root DIR)'}.
      </p>
    {/if}
  </div>
</dialog>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 10px 10px var(--pad);
    border-bottom: var(--hairline);
  }

  .head h2 {
    font-size: 1.2rem;
  }

  .body {
    padding: var(--pad);
    display: flex;
    flex-direction: column;
    gap: var(--pad);
    overflow-y: auto;
    max-height: calc(100dvh - 120px);
  }

  /* The photo button takes the room; the project button its own width. */
  .pick {
    display: flex;
    gap: 8px;
  }

  .pick button {
    flex: 1 1 0;
    min-width: 0;
    min-height: 44px;
    background: var(--fill-strong);
    color: var(--fg);
  }

  .small {
    font-size: 0.85rem;
    margin: 8px 0 0;
  }

  .browse {
    border-top: var(--hairline);
    padding-top: var(--pad);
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

  ul {
    list-style: none;
    margin: 0 0 var(--pad);
    padding: 0;
  }

  /* As tall as every row; the drawn rows are moved down inside it. */
  .files-box {
    position: relative;
    margin: var(--pad) 0;
  }

  .files {
    margin: 0;
    display: grid;
    gap: 12px;
  }

  .files button {
    position: relative;
    width: 100%;
    flex-direction: column;
    align-items: stretch;
    padding: 0;
    gap: 6px;
    background: none;
    font-weight: 400;
  }

  .files button:hover:not(:disabled) {
    background: none;
  }

  .files button:hover img {
    filter: brightness(0.9);
  }

  .files .thumb {
    position: relative;
    display: block;
    width: 100%;
    max-width: none;
    aspect-ratio: 4 / 3;
    border-radius: 10px;
    background: var(--fill);
    overflow: hidden;
  }

  .files img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  /* A thumbnail still being made (lib/fade.ts): a soft band of light
     sweeps across it every 1.6 s. With reduced motion, a still, faint
     fill instead. From photoRx 0.14.0's grid (D-80). */
  .thumb:global(.coming)::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgb(255 255 255 / 0.14) 50%, transparent 70%);
    transform: translateX(-100%);
    animation: sheen 1.6s ease-in-out infinite;
  }

  @keyframes sheen {
    to {
      transform: translateX(100%);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .thumb:global(.coming)::after {
      animation: none;
      transform: none;
      background: rgb(255 255 255 / 0.05);
    }
  }

  .files span {
    font-size: 0.78rem;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
  }

  /* A project's or a raw's tag (D-98), on its thumbnail's corner. */
  .files .badge {
    position: absolute;
    top: 6px;
    left: 6px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 0.7rem;
    background: var(--glass);
    backdrop-filter: blur(8px);
    color: var(--accent);
  }

  .err {
    color: var(--danger);
  }
</style>
