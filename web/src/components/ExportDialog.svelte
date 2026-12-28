<!-- RX-UI: the export sheet, also in photoRx, drifted. -->
<script lang="ts">
  import ExportSize from 'rx-ui/ExportSize.svelte';
  import { type Print, made } from 'rx-ui/exportsize';
  import SliderRow from 'rx-ui/SliderRow.svelte';
  // Export: download (or save on the server) at full resolution, and
  // save or load the recipe. The sheet opens on the save format in Settings,
  // whatever was saved last; another one picked here is for this time only.
  // Until that setting is chosen nothing saves, and the first one picked here
  // becomes it. Each format's own settings are remembered on this device. Save As writes into a folder on the server, one it may open (D-101),
  // with a name of your choosing (SPEC 4c, 4d).
  //
  // Or a project (.glrx, D-63) instead of the picture: the original, the
  // steps and a preview in one file, to open again on any device. A photo
  // opened from a project can be saved back over it.
  //
  // One name, at the top, for every way of saving (Phil, 2026-11-24):
  // Download, Save next to original and Save As. It suggests the name the
  // photo was last exported under, or NAME-glitch the first time (D-93),
  // until it is typed over; a taken name is asked about (TakenDialog).
  //
  // Once the photo has been saved on the server, Save over sits on top
  // (D-96, Phil's option A): the same file, format and settings, with the
  // current jams, at one tap. Everything under it is exporting as.
  import XMark from 'rx-ui/XMark.svelte';
  import Download from '@lucide/svelte/icons/download';
  import Save from '@lucide/svelte/icons/save';
  import { shownFolder } from '../lib/folders';
  import Folder from '@lucide/svelte/icons/folder';
  import { app } from '../lib/app.svelte';
  import * as api from '../lib/api';
  import { SAVE_FORMATS, WEBP_MAX_SIDE, carriesLocation, cleanPrefs, isLossy, optionsOf, type ExportPrefs } from '../lib/exportprefs';
  import { isAsShot, isRawFormat } from '../lib/raw';
  import { storageGet, storageSet } from '../lib/storage';
  import type { ExportFormat, LastSave, SaveFormat } from '../lib/types';
  import RecipePicker from './RecipePicker.svelte';
  import FolderPicker from './FolderPicker.svelte';

  const PREFS_KEY = 'glitchrx.export';

  let dialog: HTMLDialogElement;
  let recipes: RecipePicker;
  let recipeInput: HTMLInputElement;
  let picker: FolderPicker;
  let prefs = $state<ExportPrefs>(load());
  /** The save format in Settings: null when never chosen, undefined until read. */
  let setting = $state<SaveFormat | null | undefined>();
  /** The format this save is in, once there is one. */
  let chosen = $state<SaveFormat | null>(null);
  let formatError = $state('');
  /** Settings are being read: the format is not known yet, so not asked for. */
  let reading = $state(false);
  /** Its size, for this file alone; as it is again when the sheet opens. */
  let print = $state<Print>();
  let times = $state(0);
  let withRecipe = $state(true);
  /** Save As: the folder (relative to home). */
  let folder = $state<string | null>(null);
  /** The file name, without the extension, for every way of saving. */
  let name = $state('');
  /** Typed over: suggestions stop replacing it until the sheet opens again. */
  let typed = false;
  /** Where the photo was last saved on the server, for Save over (D-96). */
  let last = $state<LastSave | null>(null);

  function load(): ExportPrefs {
    try {
      return cleanPrefs(JSON.parse(storageGet(PREFS_KEY) ?? 'null'));
    } catch {
      return cleanPrefs(null);
    }
  }

  function set(patch: Partial<ExportPrefs>) {
    prefs = { ...prefs, ...patch };
    storageSet(PREFS_KEY, JSON.stringify(prefs));
  }

  /** Another format: for this time only, or for good when it is the first. */
  async function choose(f: SaveFormat) {
    chosen = f;
    void suggest();
    if (setting !== null) return;
    formatError = '';
    try {
      setting = (app.folderSettings = await api.putSaveFormat(f)).save_format;
    } catch (e) {
      formatError = `Not kept for next time: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  /** Save As is available: a browser on a server with settings. */
  const saveAsHere = $derived(!app.desktop && !!app.config?.settings);

  export async function show(): Promise<void> {
    dialog.showModal();
    times++;
    typed = false;
    void findLast();
    setting = undefined;
    chosen = null;
    formatError = '';
    if (app.config?.settings) {
      reading = true;
      await app.loadSettings();
      reading = false;
      if (app.folderSettings) setting = chosen = app.folderSettings.save_format;
    }
    if (saveAsHere) folder ??= app.folderSettings?.export ?? app.folderSettings?.library ?? '';
    void suggest();
  }

  /** Ask the server where the open photo was last saved (none on failure). */
  async function findLast() {
    last = null;
    const id = app.doc?.id;
    if (!id) return;
    try {
      const l = await api.lastSave(id);
      if (app.doc?.id === id) last = l;
    } catch {
      // No Save over then; everything else still works.
    }
  }

  /** The format's name as the format buttons say it. */
  const formatLabel = (f: ExportFormat) => FORMATS.find((x) => x.id === f)?.label ?? f;

  /**
   * The server's suggestion (D-93): the name last exported under, else the
   * -glitch name (a picture of a project takes its name), never the open
   * photo's own file in the Save As folder or next to it.
   */
  async function suggest() {
    const doc = app.doc;
    if (!doc || typed || app.desktop) return;
    const ask = (f: string | null) => api.suggestName(doc.id, f, opts.format, project);
    // Never blank (Phil, 2026-11-24): if the folder's name cannot be had
    // (the folder has gone), the download's; if the server cannot answer
    // at all (it restarted and forgot the photo), one made here the same way.
    let next: string;
    try {
      next = await ask(saveAsHere ? folder : null);
    } catch {
      try {
        next = await ask(null);
      } catch {
        next = localName();
      }
    }
    if (!typed) name = next;
  }

  /** The download name without the server: the project's, or the photo's -glitch. */
  function localName(): string {
    const doc = app.doc;
    if (!doc) return '';
    const stem = (n: string) => n.replace(/\.[^.]*$/, '');
    if (doc.project && !project) return stem(doc.project);
    return `${stem(doc.name).replace(/-glitch(-\d+)?$/, '')}-glitch`;
  }

  async function changeFolder() {
    const f = await picker.pick('Save in', folder);
    if (f === null) return;
    folder = f;
    void suggest();
  }

  // TIFF and PNG are written at the photo's depth (D-97); the others are
  // always 8-bit.
  const wide = $derived(app.doc?.depth === 16);
  // A raw nothing changes goes out as a raw DNG, its sensor data (D-98).
  const untouchedRaw = $derived(
    isRawFormat(app.doc?.format) && !app.recipe.steps.some((s) => s.enabled) && !app.recipe.crop && !app.recipe.work_size && isAsShot(app.recipe.develop),
  );
  const FORMATS: { id: ExportFormat; label: string; note: string }[] = $derived([
    { id: 'tiff', label: 'TIFF', note: `Uncompressed ${wide ? '16' : '8'}-bit RGB with the color profile: ready for masking in Photoshop. Large.` },
    { id: 'png', label: 'PNG', note: `Lossless${wide ? ', 16-bit,' : ''} and smaller than TIFF. Every pixel exactly as bent.` },
    { id: 'jpeg', label: 'JPEG', note: 'Small and readable everywhere.' },
    { id: 'webp', label: 'WebP', note: 'Smaller than JPEG at the same look, or lossless and smaller than PNG.' },
    { id: 'avif', label: 'AVIF', note: 'The smallest files. Slow to encode: about 10 seconds for a 20 MP photo at speed 6.' },
    {
      id: 'dng',
      label: 'DNG',
      note: untouchedRaw
        ? 'This raw is unedited: its sensor data goes out as a raw DNG, lossless, to develop in Lightroom or darktable. No location.'
        : '16-bit linear DNG, to take further in Lightroom or darktable. Very large: 50 to 125 MB for 26 MP. Camera details kept, never the location.',
    },
    {
      id: 'bmp',
      label: 'BMP',
      note: 'An uncompressed 24-bit Windows bitmap, for bending further in Audacity. No color profile or camera details.',
    },
  ]);

  const doc = $derived(app.doc);
  const project = $derived(chosen === 'glrx');
  /** The format sent. While none is chosen nothing is, but a name is suggested. */
  const fmt = $derived<SaveFormat>(chosen ?? 'glrx');
  /** The settings, and the name if there is one (else the server's automatic name). */
  const opts = $derived({ ...optionsOf(prefs, fmt), ...(print && !project ? { print } : {}), ...(name.trim() && !app.desktop ? { file_name: name.trim() } : {}) });
  /** The extension Save As adds. */
  const ext = $derived(fmt === 'jpeg' ? 'jpg' : fmt === 'tiff' ? 'tif' : fmt);
  /** Recipe files go beside pictures; a project holds its own. */
  const recipeBeside = $derived(withRecipe && !project);

  /** Save over the project the photo was opened from, once asked. */
  function replaceProject() {
    if (!doc?.project || !confirm(`Replace ${doc.project} with these jams?`)) return;
    void run(() => app.saveOnServer({ ...opts, replace: true }, false));
  }
  const canvas = $derived(app.canvasSize);
  const cropped = $derived(app.scaledBackSize);
  /** The finished picture without its canvas. */
  const bare = $derived(app.recipe.scale_back ? cropped : canvas);
  const out = $derived(bare && made(print, bare, app.recipe.paper).px);
  const tooBigForWebp = $derived(!!out && Math.max(out.w, out.h) > WEBP_MAX_SIDE);
  // Shrunk to a work size: the crop (or photo) and the canvas differ.
  const shrunk = $derived(!!cropped && !!canvas && canvas.w !== cropped.w);
  const blocked = $derived(!chosen || (chosen === 'webp' && tooBigForWebp));

  async function run(action: () => Promise<void>) {
    dialog.close();
    await action();
  }

  function loadRecipe() {
    const f = recipeInput.files?.[0];
    if (!f) return;
    dialog.close();
    void app.importRecipe(f);
    recipeInput.value = '';
  }
</script>

{#snippet slider(label: string, value: number, min: number, max: number, onset: (v: number) => void, hint = '')}
  <SliderRow name={label} pos={value - min} max={max - min} value={String(value)} chars={String(max).length} help={hint} oninput={(p) => onset(p + min)} />
{/snippet}

<dialog bind:this={dialog} aria-labelledby="export-title">
  <div class="window-head lip closes">
    <h2 id="export-title">Export</h2>
    <button class="icon-btn flat" onclick={() => dialog.close()} title="Close" aria-label="Close"><XMark /></button>
  </div>

  <div class="body scroll-well">
    {#if last}
      <button class="group over" onclick={() => run(() => app.saveOver(last!, prefs.location))} disabled={!doc}>
        <Save size={22} strokeWidth={1.75} />
        <span class="what">
          <span class="verb">Save over</span>
          <span class="file">{last.file}</span>
          <span class="dim small">{last.folder}{last.project ? '' : `, ${formatLabel(last.format)} as before`}</span>
        </span>
      </button>
      <h3 class="section-label">Or export as</h3>
    {/if}
    {#if !app.desktop}
      <label class="group row name">
        <span class="lbl">Name</span>
        <input
          type="text"
          bind:value={name}
          oninput={() => (typed = true)}
          autocapitalize="off"
          autocomplete="off"
          spellcheck="false"
          aria-label="File name"
        />
        {#if chosen}<span class="dim ext">.{ext}</span>{/if}
      </label>
    {/if}
    <label class="group row name">
      <span class="lbl">Format</span>
      <span class="said">
        {#if setting && chosen !== setting}<span class="dim small">This time only</span>{/if}
      </span>
      <select
        class:blank={!chosen}
        value={chosen ?? ''}
        disabled={reading}
        onchange={(e) => choose(e.currentTarget.value as SaveFormat)}
        aria-label="Format"
      >
        {#if !chosen}<option value="" disabled>Choose</option>{/if}
        {#each SAVE_FORMATS as f (f.id)}<option value={f.id}>{f.label}</option>{/each}
      </select>
    </label>
    {#if formatError}
      <p class="warn small note">{formatError}</p>
    {:else if setting === null && !chosen}
      <p class="dim small note">Choose a format to save. It is kept for every device; change it in Settings.</p>
    {/if}

    {#if project}
    <section class="group">
      <p class="small">
        The original photo, every jam and a preview, in one .glrx file: open it again on any device and carry on, as with a .psd.
      </p>
      <p class="dim small">The photo goes in as it is, where it was taken only if Include location is on.</p>
      <!-- Whether the project carries the smushed jams (0.10.0), and the
           pictures and sounds only they use. -->
      {#if app.recipe.smush?.jams.length}
        {@const only = app.keptAssets()}
        {@const on = app.recipe.smush.keep !== false}
        <label class="opt">
          <span>
            Keep the smushed jams
            <span class="dim small block">
              So you can unsmush after reopening it.{#if only.names.length}
                {on ? 'Keeps' : 'Leaves out'} {only.names.join(', ')}{on && only.bytes
                  ? ` (${only.bytes >= 1e6 ? `${(only.bytes / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(only.bytes / 1e3))} KB`})`
                  : ''}.{/if}
            </span>
          </span>
          <input
            class="switch"
            type="checkbox"
            checked={app.recipe.smush.keep !== false}
            onchange={(e) => app.setSmushKeep(e.currentTarget.checked)}
          />
        </label>
      {/if}
      <div class="buttons">
        {#if app.desktop}
          <button class="button primary" onclick={() => run(() => app.saveAs(opts, false))} disabled={!doc}>
            <Save size={18} strokeWidth={2} /> Save as...
          </button>
        {:else}
          <button class="button primary" onclick={() => run(() => app.download(opts))} disabled={!doc}>
            <Download size={18} strokeWidth={2} /> Download
          </button>
        {/if}
        {#if doc?.path && !app.desktop}
          {#if doc.project}
            <button class="button" onclick={replaceProject}>
              <Save size={18} strokeWidth={1.75} /> Save over {doc.project}
            </button>
            <button class="button" onclick={() => run(() => app.saveOnServer(opts, false))}>Save as new</button>
          {:else}
            <button class="button" onclick={() => run(() => app.saveOnServer(opts, false))}>
              <Save size={18} strokeWidth={1.75} /> Save next to original
            </button>
          {/if}
        {/if}
      </div>
    </section>
    {:else}
    <section class="group">
      {#if chosen}<p class="dim small">{FORMATS.find((f) => f.id === chosen)?.note}</p>{/if}
      {#if wide && chosen && chosen !== 'tiff' && chosen !== 'png' && chosen !== 'dng'}
        <p class="dim small">8 bits per channel: TIFF and PNG keep this photo's 16.</p>
      {/if}

      {#if chosen === 'jpeg'}
        {@render slider('Quality', prefs.jpegQuality, 1, 100, (v) => set({ jpegQuality: v }))}
      {:else if chosen === 'webp'}
        <div class="segmented" role="radiogroup" aria-label="WebP compression">
          <button role="radio" aria-checked={!prefs.webpLossless} class:on={!prefs.webpLossless} onclick={() => set({ webpLossless: false })}>Lossy</button>
          <button role="radio" aria-checked={prefs.webpLossless} class:on={prefs.webpLossless} onclick={() => set({ webpLossless: true })}>Lossless</button>
        </div>
        {#if !prefs.webpLossless}
          {@render slider('Quality', prefs.webpQuality, 1, 100, (v) => set({ webpQuality: v }))}
        {/if}
        {#if tooBigForWebp}
          <p class="warn small">WebP holds at most {WEBP_MAX_SIDE} pixels a side; this export is {out?.w}x{out?.h}.</p>
        {/if}
      {:else if chosen === 'avif'}
        {@render slider('Quality', prefs.avifQuality, 1, 100, (v) => set({ avifQuality: v }))}
        {@render slider('Speed', prefs.avifSpeed, 1, 10, (v) => set({ avifSpeed: v }), '1 smallest, 10 fastest')}
        {#if doc && !doc.avif_keeps_profile}
          <p class="warn small">
            AVIF cannot carry this photo's color profile{doc.profile ? ` (${doc.profile})` : ''}, so colors may shift. TIFF, PNG, JPEG and WebP keep it.
          </p>
        {/if}
      {/if}
      {#if shrunk && cropped && canvas}
        <div class="segmented" role="radiogroup" aria-label="Export size">
          <button role="radio" aria-checked={!app.recipe.scale_back} class:on={!app.recipe.scale_back} onclick={() => app.setScaleBack(false)}>
            {canvas.w}x{canvas.h}
          </button>
          <button role="radio" aria-checked={!!app.recipe.scale_back} class:on={!!app.recipe.scale_back} onclick={() => app.setScaleBack(true)}>
            {cropped.w}x{cropped.h}
          </button>
        </div>
        <p class="dim small">
          The jams run at the work size. Export it at that size, or enlarged back to the photo's with hard pixel edges, so the coarse texture stays crisp. Saved in the setlist.
        </p>
      {/if}
      {#if bare}
        {#key times}<ExportSize photo={bare} paper={app.recipe.paper} bind:print />{/key}
      {/if}
      {#if isLossy(prefs, fmt)}
        <p class="dim small">Lossy: fine glitch texture (single-pixel noise, hard stripes) is smoothed a little. TIFF, PNG and lossless WebP keep every pixel.</p>
      {/if}

      <div class="buttons">
        {#if app.desktop}
          <button class="button primary" onclick={() => run(() => app.saveAs(opts, withRecipe))} disabled={!doc || blocked}>
            <Save size={18} strokeWidth={2} /> Save as...
          </button>
        {:else}
          <button class="button primary" onclick={() => run(() => app.download(opts))} disabled={!doc || blocked}>
            <Download size={18} strokeWidth={2} /> Download
          </button>
        {/if}
        {#if doc?.path && !app.desktop}
          <button class="button" onclick={() => run(() => app.saveOnServer(opts, withRecipe))} disabled={blocked}>
            <Save size={18} strokeWidth={1.75} /> {doc.project ? 'Save next to project' : 'Save next to original'}
          </button>
        {/if}
      </div>
      {#if app.desktop}
        <p class="dim small">Suggests the next free -glitch name next to the original. The original is never written.</p>
      {:else if doc?.path}
        <p class="dim small">Saved with the name above, next to the {doc.project ? 'project' : 'original'}. If the name is taken, you choose: replace it or keep both. The original is never written.</p>
      {/if}
    </section>
    {/if}

    <!-- D-109, as photoRx's D-87: one switch for every kind of export,
         Download, Save and Save over alike. The camera's info always goes
         in; where the photo was taken only when asked. -->
    <label class="opt" class:off={!carriesLocation(fmt)}>
      <span>Include location</span>
      <input
        class="switch"
        type="checkbox"
        checked={prefs.location && carriesLocation(fmt)}
        disabled={!carriesLocation(fmt)}
        onchange={(e) => set({ location: e.currentTarget.checked })}
      />
    </label>
    <p class="dim small note">
      {#if carriesLocation(fmt)}
        GPS from the camera or phone. Off for photos you post. The camera, lens, date and exposure always go in.
      {:else}
        {chosen === 'bmp'
          ? 'A bitmap has no place for metadata: no location, no camera info.'
          : 'WebP and AVIF carry no metadata yet: no location, no camera info.'}
      {/if}
    </p>

    {#if saveAsHere}
      <h3 class="section-label">Save as</h3>
      <section class="group">
        <div class="row">
          <span class="lbl">Folder</span>
          <button class="plain folder" onclick={changeFolder} title="Choose the folder">
            <Folder size={16} strokeWidth={1.75} />
            <span class="path">{shownFolder(folder ?? '')}</span>
          </button>
        </div>
        <div class="buttons">
          <button
            class="button primary"
            onclick={() => run(() => app.saveTo(opts, folder ?? '', name.trim(), recipeBeside))}
            disabled={!doc || blocked || !name.trim() || folder === null}
          >
            <Save size={18} strokeWidth={2} /> Save
          </button>
        </div>
        <p class="dim small">With the name above, on the server, in a folder it may open. If the name is taken, you choose: replace it or keep both. The default folder is the export folder in Settings.</p>
      </section>
    {/if}

    {#if !project && (app.desktop || doc?.path || saveAsHere)}
      <label class="opt">
        <span>Also save the setlist beside it</span>
        <input class="switch" type="checkbox" bind:checked={withRecipe} />
      </label>
    {/if}

    <h3 class="section-label">Setlist</h3>
    <section class="group">
      <p class="dim small">
        Every jam, parameter and seed. Replay it with
        <code>glitchrx --setlist FILE photo.jpg</code> or load it here.
      </p>
      <div class="buttons">
        {#if !app.desktop}
          <button class="button" onclick={() => run(() => app.downloadRecipe())} disabled={app.recipe.steps.length === 0}>Download setlist</button>
        {/if}
        <button class="button" onclick={() => recipeInput.click()}>Load setlist</button>
        <button class="button" onclick={() => recipes.open()}>Saved on the server</button>
        <!-- No accept filter: iOS has no file type for .toml and would grey the
             recipe out. The server checks what is picked. -->
        <input bind:this={recipeInput} type="file" class="visually-hidden" onchange={loadRecipe} tabindex="-1" />
      </div>
    </section>
  </div>
</dialog>

<FolderPicker bind:this={picker} />
<RecipePicker bind:this={recipes} />

<style>
  /* The format's note, between its name and its value. */
  .said {
    flex: 1;
    min-width: 0;
    line-height: 1.3;
  }

  select.blank {
    color: var(--accent);
    font-weight: 600;
  }

  .body {
    padding: 8px var(--pad) var(--pad);
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    max-height: calc(100dvh - 120px);
  }

  .section-label {
    margin: 10px 4px 0;
  }

  /* Save over (D-96): one card that is one button, the file it writes in
     full. Shown once the photo has been saved on the server. */
  .group.over {
    /* A button, so not shrunk by the scrolling column, and laid out as
       the cards are rather than centered as buttons are. */
    flex: none;
    flex-direction: row;
    justify-content: flex-start;
    align-items: center;
    gap: 14px;
    margin-top: 6px;
    padding: 14px;
    border: none;
    color: var(--accent);
    text-align: left;
    font: inherit;
    cursor: pointer;
  }

  .over .what {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    color: var(--fg);
  }

  .over .verb {
    color: var(--accent);
    font-weight: 600;
  }

  .over .file {
    overflow-wrap: anywhere;
  }

  .over:active {
    opacity: 0.7;
  }

  /* The name: one row on its own card, above everything it applies to. */
  .group.name {
    flex-direction: row;
    margin-top: 6px;
    padding: 10px 14px;
  }

  .group {
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .block {
    display: block;
    margin-top: 2px;
  }

  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
    padding: 12px 14px;
    cursor: pointer;
  }

  /* A switch that does not apply to the chosen format. */
  .opt.off {
    opacity: 0.5;
    cursor: default;
  }

  /* The switch's note, under it rather than a full gap away. */
  .note {
    margin: -6px 14px 0;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .lbl {
    flex: none;
    width: 4em;
    font-size: 0.9rem;
    font-weight: 500;
  }

  .row input[type='text'] {
    flex: 1;
    min-width: 0;
  }

  .ext {
    flex: none;
    font-size: 0.9rem;
  }

  .folder {
    flex: 1;
    min-width: 0;
    justify-content: flex-start;
    gap: 8px;
    color: var(--accent);
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .warn {
    color: var(--danger);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .small {
    font-size: 0.85rem;
    margin: 0;
  }
</style>
