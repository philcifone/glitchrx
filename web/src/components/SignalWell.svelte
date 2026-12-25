<!-- How one jam turned the picture's bytes into sound and back: a short
     stretch of the real stream, as the jam read it and as it wrote it, from
     the render on screen. Each column is one sample, under its bytes. -->
<script lang="ts">
  import { format, hex, level, wave, type Heard } from '../lib/machine';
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
  const h = $derived(heard ?? null);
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
  <h3>Signal <span>{jam.n} {jam.name}{size && h ? `, at ${size}` : ''}</span></h3>
  <div class="term">
    {#if h}
      <p>{format(h)}</p>
      <p class="dim">
        from byte {h.at.toLocaleString('en-US')}{h.windows > 1 ? `, hit ${h.window} of ${h.windows}` : ''}{h.changed ? '' : ', no change here'}
      </p>
      {#if !h.pixels}
        <svg viewBox="0 -1.05 100 2.1" preserveAspectRatio="none" aria-hidden="true">
          <path class="zero" d="M0 0H100" />
          <path class="was" d={wave(h.before.samples, h.channels)} />
          <path class="now" d={wave(h.after.samples, h.channels)} />
        </svg>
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
    height: 56px;
    margin: 6px 0;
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
