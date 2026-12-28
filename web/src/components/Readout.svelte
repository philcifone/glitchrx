<!-- The opened bottom bar: what the last render did, jam by jam, then the
     bytes one of them read and wrote as sound, what is held in memory, the
     photo, and the log's last lines. Only measured numbers; a jam that did
     not run says so instead of showing a time. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import FoldVertical from '@lucide/svelte/icons/fold-vertical';
  import { app } from '../lib/app.svelte';
  import { iconFor } from '../lib/icons';
  import { isAsShot, describeDevelop, isRawFormat } from '../lib/raw';
  import * as api from '../lib/api';
  import { foldLog, logLine, type Machine, type Signal } from '../lib/machine';
  import SignalWell from './SignalWell.svelte';
  import { headline, rest, rows, shownMs, subline } from '../lib/readout';

  const r = $derived(app.lastRender);
  const list = $derived(r ? rows(r) : []);
  const other = $derived(r && list.length ? rest(r) : null);
  /** Bars are to the slowest jam; the rest may be longer than that. */
  const slowest = $derived(Math.max(0, ...list.map((j) => j.ms ?? 0)));
  // -- The server's side of it, asked for while this is open -----------------

  let machine = $state.raw<Machine | null>(null);
  /** The bytes of the last few renders, by their number, so a remembered
   *  picture still has them. */
  let signals = $state.raw(new Map<number, Signal>());
  /** A render had the caches when asked: what was last seen stands. */
  let memory = $state.raw<Machine['memory']>(null);
  let asking = false;
  let again = false;

  /** One request at a time; renders that finish meanwhile make one more. */
  async function ask() {
    if (asking) {
      again = true;
      return;
    }
    asking = true;
    const id = app.lastRender?.id;
    try {
      machine = await api.machine(app.doc?.id, id);
      memory = machine.memory ?? memory;
      if (id && machine.signal) {
        signals = new Map([...signals, [id, machine.signal] as const].slice(-24));
      }
    } catch {
      // The bar does without: a server that is gone says so elsewhere.
    }
    asking = false;
    if (again) {
      again = false;
      void ask();
    }
  }
  $effect(() => {
    void app.doc?.id;
    void app.lastRender;
    void app.error;
    untrack(ask);
  });

  // The jam whose bytes are shown: the one being edited (the first to run
  // again after kept ones), until another row is tapped.
  let picked = $state<number | null>(null);
  $effect(() => {
    const t = r?.times;
    if (r && t && t.kept > 0 && t.kept < r.jams.length) picked = r.jams[t.kept].n;
  });
  const signal = $derived(r?.id ? signals.get(r.id) : undefined);
  // Before either, the first that works on sound rather than on pixels.
  const shown = $derived(list.find((j) => j.n === picked) ?? list.find((_, i) => signal?.jams[i - signal.kept]?.pixels === false) ?? list[0]);
  const heard = $derived(shown && signal ? signal.jams[list.indexOf(shown) - signal.kept] : undefined);

  const log = $derived(foldLog((machine?.log ?? []).map(logLine)).slice(-8));

  const held = $derived.by(() => {
    const out: [string, string][] = [];
    if (machine?.process) out.push(['glitchRx, in all', mb(machine.process)]);
    const m = memory;
    if (m) {
      out.push(['Photo, decoded', mb(m.photo)]);
      out.push(['Previews', `${m.jams} ${m.jams === 1 ? 'jam' : 'jams'}, ${mb(m.previews)}`]);
      out.push(['Full size', m.fulls ? `${m.fulls} ${m.fulls === 1 ? 'picture' : 'pictures'}, ${mb(m.full)}` : 'none']);
    }
    const b = app.resultsKept;
    // Read again as each render lands.
    if (r) out.push(['Finished, in this browser', b.count ? `${b.count}, ${mb(b.bytes)}` : 'none']);
    return out;
  });

  const NOTES = { ran: '', kept: 'kept', stopped: 'stopped here', waiting: 'not reached' };

  const mb = (n: number) => (n >= 1 << 30 ? `${(n / (1 << 30)).toFixed(2)} GB` : n >= 1 << 20 ? `${(n / (1 << 20)).toFixed(1)} MB` : `${Math.round(n / 1024)} KB`);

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
    if (isRawFormat(d.format) && app.recipe.develop && !isAsShot(app.recipe.develop)) out.push(['Raw', describeDevelop(app.recipe.develop)]);
    if (p && c) {
      const same = c.w === p.w && c.h === p.h;
      out.push(['Work size', same ? 'Full' : `${c.w} × ${c.h}${app.recipe.crop ? ', cropped' : ''}`]);
    }
    const live = app.lastLive;
    if (live) out.push(['While you drag', `${shownMs(live.ms)}, approximate at ${live.w} × ${live.h}`]);
    return out;
  });
</script>

<!-- One column on a phone; side by side where there is room. -->
<div class="readout"><div class="cols">
{#if !app.doc}
  <p class="dim">No photo open.</p>
{:else}
  <div class="col">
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
        <li class="pick" class:on={j === shown}>
          <span class="n">{j.n}</span>
          <span class="icon"><Icon size={16} strokeWidth={1.75} /></span>
          <!-- Its ::after covers the row, so all of it can be tapped. -->
          <button class="jam" title="Show the bytes {j.name} read and wrote" aria-pressed={j === shown} onclick={() => (picked = j.n)}>{j.name}</button>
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
  </div>

  {#if shown && r}
    <SignalWell jam={shown} {heard} asked={!!r.id && !signal} size={signal && `${signal.width} × ${signal.height}`} />
  {/if}

  <div class="col">
  {#if held.length}
    <section>
      <h3>Memory</h3>
      <dl>
        {#each held as [label, value] (label)}
          <dt>{label}</dt>
          <dd>{value}</dd>
        {/each}
      </dl>
    </section>
  {/if}

  <section>
  <h3>Photo</h3>
  <dl>
    {#each facts as [label, value] (label)}
      <dt>{label}</dt>
      <dd>{value}</dd>
    {/each}
  </dl>
  </section>
  </div>
{/if}

{#if log.length}
  <section>
    <h3>Log</h3>
    <ol class="term log">
      {#each log as l, i (i)}
        <li class={l.level}><time>{l.time}</time> {l.text}</li>
      {/each}
    </ol>
  </section>
{/if}
</div></div>

<style>
  .readout {
    container-type: inline-size;
  }
  .cols,
  .col {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  /* Two by two, then all four in a row. */
  @container (min-width: 700px) {
    .cols {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 18px 28px;
      align-items: start;
    }
  }
  @container (min-width: 1180px) {
    .cols {
      grid-template-columns: minmax(0, 1.1fr) minmax(0, 1.2fr) minmax(0, 0.9fr) minmax(0, 1.2fr);
    }
  }

  h3 {
    margin: 0 0 6px;
    font: 500 0.72rem/1.2 var(--font);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  .log {
    list-style: none;
    margin: 0;
  }
  /* A long line goes on under its text, not under its time. */
  .log li {
    padding-left: 9ch;
    text-indent: -9ch;
    overflow-wrap: anywhere;
  }
  .log time {
    color: var(--fg-dim);
  }
  .log .warn {
    color: var(--warn);
  }
  .log .error {
    color: var(--danger);
  }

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
  .pick {
    position: relative;
  }
  .pick .jam {
    min-height: 0;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    box-shadow: none;
    color: inherit;
    font: inherit;
    line-height: 1.35;
    display: block;
    border-radius: 0; /* or it cuts the first letter's foot off */
    text-align: left;
  }
  .pick .jam::before {
    content: none;
  }
  .pick .jam::after {
    content: '';
    position: absolute;
    inset: -4px -6px;
    border-radius: 6px;
    background: none;
    box-shadow: none;
  }
  .pick.on .jam::after {
    background: var(--accent-soft);
    z-index: -1;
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
