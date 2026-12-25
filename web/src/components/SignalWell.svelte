<!-- How one jam turned the picture's bytes into sound and back: a short
     stretch of the real stream, as the jam read it and as it wrote it, from
     the render on screen. Each column is one sample, under its bytes. -->
<script lang="ts">
  import { axis, format, hex, level, wave, type Axis, type Heard } from '../lib/machine';
  import type { Row } from '../lib/readout';

  interface Props {
    jam: Row;
    /** Undefined when it did not run; null when it reads no stream. */
    heard: Heard | null | undefined;
    /** The bytes are on their way. */
    asked: boolean;
    size?: string;
  }
  let { jam, heard, asked, size }: Props = $props();

  /** More than fit: what does not is cut, a whole column at a time. */
  const COLUMNS = 24;
  // While the next bytes are on their way, or the jam was kept (so the same
  // still hold), the last ones stay: the box keeps its height, and the wave
  // changes in place.
  let last = $state.raw<{ of: string; heard: Heard; size?: string } | null>(null);
  const of = $derived(`${jam.n} ${jam.effect}`);
  $effect(() => {
    if (heard) last = { of, heard, size };
  });
  const held = $derived(heard === undefined && last?.of === of ? last : null);
  const h = $derived(heard ?? held?.heard ?? null);
  const at = $derived(heard ? size : held?.size);

  // Not $state: the axis is worked out from the one before it.
  let before: { of: string; axis: Axis } | undefined;
  const scale = $derived.by(() => {
    if (!h) return { lo: -1, hi: 1 };
    const next = axis([...h.trace.before, ...h.trace.after], before?.of === of ? before.axis : undefined);
    before = { of, axis: next };
    return next;
  });
  const signed = (x: number) => `${x < 0 ? '-' : '+'}${Math.abs(x).toFixed(2)}`;
  const group = $derived(h?.pixels ? 3 : (h?.width ?? 1));
  const read = $derived(h ? hex(h.before.bytes, group).slice(0, COLUMNS) : []);
  const wrote = $derived(h ? hex(h.after.bytes, group).slice(0, COLUMNS) : []);

  const why = $derived(
    asked
      ? 'listening'
      : heard === null
        ? 'moves pixels directly: no sound to show'
        : jam.state === 'kept'
          ? 'kept from before: it did not run this time'
          : jam.state === 'stopped' || jam.state === 'waiting'
            ? 'did not finish'
            : 'no bytes kept from this render',
  );
</script>

<section>
  <h3>Signal <span>{jam.n} {jam.name}{at && h ? `, at ${at}` : ''}</span></h3>
  <div class="term">
    {#if h}
      <p>{format(h)}</p>
      <p class="dim">
        from byte {h.at.toLocaleString('en-US')}{h.windows > 1 ? `, hit ${h.window} of ${h.windows}` : ''}{h.changed ? '' : ', no change here'}
      </p>
      {#if !h.pixels}
        <!-- Up is up: SVG counts down. -->
        <svg viewBox="0 {-scale.hi} 100 {scale.hi - scale.lo}" preserveAspectRatio="none" aria-hidden="true">
          <path class="zero" d="M0 0H100" />
          <path class="was" d={wave(h.trace.before, h.channels)} />
          <path class="now" d={wave(h.trace.after, h.channels)} />
        </svg>
        <p class="dim axis"><span>half a row{h.trace.step > 1 ? `, 1 in ${h.trace.step}` : ''}</span><span>{signed(scale.lo)} to {signed(scale.hi)}</span></p>
      {/if}
      <div class="row dim" class:wide={group === 3}><span>read</span>{#each read as b, i (i)}<span>{b}</span>{/each}</div>
      {#if !h.pixels}
        <div class="row" class:wide={group === 3}><span class="dim">audio</span>{#each read as _, i (i)}<span>{level(h.before.samples[i])}</span>{/each}</div>
        <div class="row now" class:wide={group === 3}><span class="dim">bent</span>{#each read as _, i (i)}<span>{level(h.after.samples[i])}</span>{/each}</div>
      {/if}
      <div class="row dim" class:wide={group === 3}><span>wrote</span>{#each wrote as b, i (i)}<span class:diff={b !== read[i]}>{b}</span>{/each}</div>
    {:else}
      <p class="dim">{why}</p>
    {/if}
  </div>
</section>

<style>
  h3 {
    margin: 0 0 6px;
    font: 500 0.72rem/1.2 var(--font);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }
  h3 span {
    margin-left: 6px;
    letter-spacing: 0;
    text-transform: none;
  }
  p {
    margin: 0;
  }
  .axis {
    display: flex;
    justify-content: space-between;
    margin-bottom: 6px;
  }
  .dim {
    color: var(--fg-dim);
  }

  /* One line of whole columns: those that do not fit go to a second row,
     which has no height. */
  .row {
    display: grid;
    grid-template-columns: 6ch repeat(auto-fill, var(--col, 7ch));
    grid-template-rows: auto;
    grid-auto-rows: 0;
    column-gap: 2ch;
    overflow: hidden;
    white-space: pre;
  }
  .row.wide {
    --col: 8ch; /* three bytes to a column */
  }
  .now,
  .diff {
    color: var(--accent);
  }

  svg {
    display: block;
    width: 100%;
    height: 84px;
    margin: 6px 0 2px;
  }
  path {
    fill: none;
    vector-effect: non-scaling-stroke;
    stroke-width: 1.25;
    stroke-linejoin: round;
  }
  .zero {
    stroke: var(--fill-strong);
  }
  .was {
    stroke: var(--fg-dim);
  }
  path.now {
    stroke: var(--accent);
  }
</style>
