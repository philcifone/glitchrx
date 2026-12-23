<script lang="ts">
  // The bottom bar's line: photo facts, render time, messages, and the
  // running server's version at the right end (as photoRx 0.17.0's: dim, on
  // phones too, with or without a photo; a message takes the whole line).
  // It opens to what the last render did (Readout.svelte). App draws it
  // twice: as the closed bar, and as the front of the opened one.
  import { app } from '../lib/app.svelte';
  import { describeDevelop, isRawFormat } from '../lib/raw';
  import BarLine from './BarLine.svelte';
  import FileName from './FileName.svelte';

  interface Props {
    open: boolean;
    ontoggle: () => void;
    phone: boolean;
    /** The opened bar's front, not the closed bar. */
    front?: boolean;
  }
  let { open, ontoggle, phone, front = false }: Props = $props();

  const controls = $derived(open ? 'last-render' : undefined);
  /** The photo's size upright, as shown (turned by the setlist's quarter turns). */
  const p = $derived(app.photoSize ?? { w: 0, h: 0 });
  const mb = (n: number) => (n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`);
</script>

{#snippet name()}
  <!-- A project shows its own name; its original is in the tooltip. -->
  {#if app.doc}
    <FileName
      name={app.doc.project ?? app.doc.name}
      title={app.doc.project ? `${app.doc.project}: ${app.doc.name}` : (app.doc.path ?? app.doc.name)}
    />
  {/if}
{/snippet}

{#snippet facts()}
  {#if app.error}
    <span class="err message" role="alert">
      {app.error}
      <button class="button dismiss" onclick={() => app.dismissError()} aria-label="Dismiss">ok</button>
    </span>
  {:else if app.notice}
    <span class="ok message" role="status">{app.notice}</span>
  {:else if app.doc}
    {@render name()}
    <!-- A phone has room for the name and the time; the rest is in the
         opened bar. -->
    {#if !phone}
      <span title={app.recipe.work_size || app.recipe.crop ? 'The photo, and the canvas the jams run on (cropped, at the work size)' : undefined}>
        <!-- Upright: turned by the setlist's quarter turns, as shown. -->
        {p.w}x{p.h}{#if app.canvasSize && (app.canvasSize.w !== p.w || app.canvasSize.h !== p.h)}<span class="dim">{` at ${app.canvasSize.w}x${app.canvasSize.h}`}</span>{/if}
      </span>
      <span>
        {app.doc.format}{app.doc.depth === 16 ? ', 16-bit' : ''}{app.doc.orientation !== 1 ? ', turned upright' : ''}{app.doc.has_icc ? ', ICC' : ''},
        {mb(app.doc.raw_len)} raw
      </span>
      {#if isRawFormat(app.doc.format) && app.recipe.develop}
        <!-- No controls for these in glitchRx (D-98): they came with a setlist or project. -->
        <span title="How this raw is developed, from the setlist's [develop] table">Raw: {describeDevelop(app.recipe.develop)}</span>
      {/if}
    {/if}
    {#if app.heavy}
      <span class="warn" title={app.heavy}>too heavy live</span>
    {:else if app.renderMs !== null}
      <!-- Remembered is always exact: a phone leaves that word out. -->
      <span class="dim">{app.remembered ? 'remembered' : `${app.renderMs} ms`}{phone && app.remembered ? '' : app.exact ? ', exact' : ', approximate'}</span>
    {/if}
  {:else}
    <span class="dim">no photo open</span>
  {/if}
{/snippet}

{#snippet version()}
  {#if !app.error && !app.notice && app.config}
    <!-- The running server's version, not the installed package's. -->
    <span class="dim version">{phone ? 'v' : 'glitchrx '}{app.config.version}</span>
  {/if}
{/snippet}

{#if phone}
  <BarLine {open} {ontoggle} {controls}>
    {@render facts()}
    {@render version()}
  </BarLine>
{:else if front}
  <!-- A desktop's bar is wider than what opens: its facts stay below. -->
  <BarLine {open} {ontoggle} {controls}>
    {@render name()}
    {@render version()}
  </BarLine>
{:else}
  <BarLine {open} {ontoggle} {controls} lead={facts}>
    {@render version()}
  </BarLine>
{/if}

<style>
  /* The version tag at the bar's right end. */
  .version {
    margin-left: auto;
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
</style>
