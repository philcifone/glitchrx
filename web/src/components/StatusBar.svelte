<script lang="ts">
  // Bottom line: photo facts, render time, messages, and the running
  // server's version at the right end (as photoRx 0.17.0's: dim, on
  // phones too, with or without a photo; a message takes the whole line).
  import { app } from '../lib/app.svelte';
  import { describeDevelop, isRawFormat } from '../lib/raw';

  /** The photo's size upright, as shown (turned by the setlist's quarter turns). */
  const p = $derived(app.photoSize ?? { w: 0, h: 0 });
  const mb = (n: number) => (n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`);
</script>

<footer>
  {#if app.error}
    <span class="err" role="alert">
      {app.error}
      <button class="button dismiss" onclick={() => app.dismissError()} aria-label="Dismiss">ok</button>
    </span>
  {:else if app.notice}
    <span class="ok" role="status">{app.notice}</span>
  {:else if app.doc}
    <!-- A project shows its own name; its original is in the tooltip. -->
    <span class="name" title={app.doc.project ? `${app.doc.project}: ${app.doc.name}` : (app.doc.path ?? app.doc.name)}>{app.doc.project ?? app.doc.name}</span>
    <span title={app.recipe.work_size || app.recipe.crop ? 'The photo, and the canvas the jams run on (cropped, at the work size)' : undefined}>
      <!-- Upright: turned by the setlist's quarter turns, as shown. -->
      {p.w}x{p.h}{#if app.canvasSize && (app.canvasSize.w !== p.w || app.canvasSize.h !== p.h)}<span class="dim">{` at ${app.canvasSize.w}x${app.canvasSize.h}`}</span>{/if}
    </span>
    <span class="wide">
      {app.doc.format}{app.doc.depth === 16 ? ', 16-bit' : ''}{app.doc.orientation !== 1 ? ', turned upright' : ''}{app.doc.has_icc ? ', ICC' : ''},
      {mb(app.doc.raw_len)} raw
    </span>
    {#if isRawFormat(app.doc.format) && app.recipe.develop}
      <!-- No controls for these in glitchRx (D-98): they came with a setlist or project. -->
      <span class="wide" title="How this raw is developed, from the setlist's [develop] table">Raw: {describeDevelop(app.recipe.develop)}</span>
    {/if}
    {#if app.heavy}
      <span class="warn" title={app.heavy}>too heavy live</span>
    {:else if app.renderMs !== null}
      <span class="dim">{app.remembered ? 'remembered' : `${app.renderMs} ms`}, {app.exact ? 'exact' : 'approximate'}</span>
    {/if}
  {:else}
    <span class="dim">no photo open</span>
  {/if}
  {#if !app.error && !app.notice && app.config}
    <!-- The running server's version, not the installed package's. -->
    <span class="dim version">glitchrx {app.config.version}</span>
  {/if}
</footer>

<style>
  footer {
    grid-area: status;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px var(--pad);
    padding-bottom: max(6px, env(safe-area-inset-bottom));
    border-top: var(--hairline);
    --under: var(--card);
    background: var(--bar);
    color: var(--fg-dim);
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
    min-height: 30px;
    position: relative;
    z-index: 2;
    white-space: nowrap;
    /* No clipping of its own: the bar's wrapper (App) does it, and here it
       would cut the ok key's side off. */
  }

  /* The version tag at the bar's right end. */
  .version {
    margin-left: auto;
    flex: none;
  }

  .name {
    font-weight: 600;
    color: var(--fg);
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .warn {
    color: var(--warn);
  }

  .err {
    color: var(--danger);
    white-space: normal;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .ok {
    color: var(--accent);
    white-space: normal;
  }

  .dismiss {
    min-height: 24px;
    padding: 0 10px;
  }

  @media (max-width: 760px) {
    .wide {
      display: none;
    }
  }
</style>
