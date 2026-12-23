<!-- The opened bottom bar: what the last render did, jam by jam, then the
     photo and the size it runs at. Only measured numbers; a jam that did
     not run says so instead of showing a time. -->
<script lang="ts">
  import FoldVertical from '@lucide/svelte/icons/fold-vertical';
  import { app } from '../lib/app.svelte';
  import { iconFor } from '../lib/icons';
  import { describeDevelop, isRawFormat } from '../lib/raw';
  import { headline, rest, rows, shownMs, subline } from '../lib/readout';

  const r = $derived(app.lastRender);
  const list = $derived(r ? rows(r) : []);
  const other = $derived(r && list.length ? rest(r) : null);
  /** Bars are to the slowest jam; the rest may be longer than that. */
  const slowest = $derived(Math.max(0, ...list.map((j) => j.ms ?? 0)));
  const NOTES = { ran: '', kept: 'kept', stopped: 'stopped here', waiting: 'not reached' };

  const mb = (n: number) => (n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`);

  const facts = $derived.by(() => {
    const d = app.doc;
    const p = app.photoSize;
    const c = app.canvasSize;
    if (!d) return [];
    const out: [string, string][] = [];
    if (p) {
      const turned = d.orientation !== 1 ? ', turned upright' : '';
      out.push(['Photo', `${p.w} × ${p.h}, ${d.format.toUpperCase()}, ${d.depth}-bit${turned}`]);
    }
    out.push(['File', `${mb(d.file_len)}, ${mb(d.raw_len)} raw`]);
    out.push(['Color profile', d.profile ?? (d.has_icc ? 'unnamed' : 'none')]);
    if (isRawFormat(d.format) && app.recipe.develop) out.push(['Raw', describeDevelop(app.recipe.develop)]);
    if (p && c) {
      const same = c.w === p.w && c.h === p.h;
      out.push(['Work size', same ? 'Full' : `${c.w} × ${c.h}${app.recipe.crop ? ', cropped' : ''}`]);
    }
    const live = app.lastLive;
    if (live) out.push(['While you drag', `${shownMs(live.ms)}, approximate at ${live.w} × ${live.h}`]);
    return out;
  });
</script>

{#if !app.doc}
  <p class="dim">No photo open.</p>
{:else}
  {#if r}
    <p class="head">
      <strong class:warn={r.heavy}>{headline(r)}</strong>
      <span class="dim">{subline(r)}</span>
    </p>
  {:else}
    <p class="dim">Nothing rendered yet.</p>
  {/if}

  {#if list.length || app.recipe.smush}
    <ul class="jams">
      {#if app.recipe.smush}
        <li>
          <span></span>
          <span class="icon"><FoldVertical size={16} strokeWidth={1.75} /></span>
          <span class="jam">smushed, {app.recipe.smush.count} {app.recipe.smush.count === 1 ? 'jam' : 'jams'}</span>
          <span></span>
          <span class="dim">not run</span>
        </li>
      {/if}
      {#each list as j (j.n)}
        {@const Icon = iconFor(j.effect)}
        <li>
          <span class="n">{j.n}</span>
          <span class="icon"><Icon size={16} strokeWidth={1.75} /></span>
          <span class="jam" title={j.name}>{j.name}</span>
          <span class="track" aria-hidden="true">
            {#if j.state === 'ran'}<i class:slowest={j.slowest} style:width={`${100 * j.share}%`}></i>{/if}
          </span>
          {#if j.ms !== null}
            <span class="ms">{shownMs(j.ms)}</span>
          {:else}
            <span class={j.state === 'stopped' ? 'warn' : 'dim'}>{NOTES[j.state]}</span>
          {/if}
        </li>
      {/each}
      {#if other !== null}
        <li class="dim" title="Fitting the picture to the screen, encoding it, and any wait">
          <span></span>
          <span></span>
          <span class="jam">the rest</span>
          <span class="track" aria-hidden="true">
            {#if slowest > 0}<i class="other" style:width={`${Math.min(100, (100 * other) / slowest)}%`}></i>{/if}
          </span>
          <span>{shownMs(other)}</span>
        </li>
      {/if}
    </ul>
  {/if}

  <dl>
    {#each facts as [label, value] (label)}
      <dt>{label}</dt>
      <dd>{value}</dd>
    {/each}
  </dl>
{/if}

<style>
  p {
    margin: 0;
  }
  .dim {
    color: var(--fg-dim);
  }
  .warn {
    color: var(--warn);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 10px;
  }
  .head strong {
    font: 400 1.5rem/1.1 var(--font-head);
    white-space: nowrap;
  }

  /* One grid for all the rows, so names, bars and times line up. */
  .jams {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: auto 20px minmax(0, auto) minmax(40px, 1fr) auto;
    gap: 7px 8px;
  }
  .jams li {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
  }
  .n {
    color: var(--fg-dim);
    font-size: 0.76rem;
    text-align: right;
  }
  .icon {
    display: grid;
    place-items: center;
    color: var(--accent);
  }
  .jam {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .jams li > :last-child {
    text-align: right;
    white-space: nowrap;
  }

  .track {
    height: 8px;
  }
  .track i {
    display: block;
    height: 100%;
    min-width: 2px;
    border-radius: 0 4px 4px 0;
    background: var(--fg-dim);
  }
  .track .slowest {
    background: var(--accent);
  }
  .track .other {
    opacity: 0.5;
  }

  dl {
    margin: 0;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 14px;
  }
  dt {
    color: var(--fg-dim);
  }
  dd {
    margin: 0;
    text-align: right;
    overflow-wrap: anywhere;
  }
</style>
