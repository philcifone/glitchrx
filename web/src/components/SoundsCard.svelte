<script lang="ts">
  // The Sounds card (0.10.0): the setlist's sounds, which jams such as the
  // vocoder can use in place of a second picture. It opens out of the
  // Sounds button in the Source card the way the Pictures card does (see
  // PicturesCard.svelte for the motion), and the two take turns.
  //
  // Each sound is a row, not a tile, since a waveform needs width: the
  // waveform, then its name and length. Tapping a row shows its details
  // and Remove, which waits until no jam uses it. Sounds come from this
  // device only (a file picker): music is rarely in the photo library.
  import Plus from '@lucide/svelte/icons/plus';
  import Lock from '@lucide/svelte/icons/lock';
  import AudioLinesOff from '@lucide/svelte/icons/audio-lines-off';
  import { app } from '../lib/app.svelte';
  import { clock, SOUND_ACCEPT } from '../lib/sounds';
  import Waveform from './Waveform.svelte';

  let card: HTMLElement;
  let input: HTMLInputElement;
  /** The row whose details show. */
  let shown = $state<string | null>(null);

  // The circle grows from under the Sounds button (as the Pictures card's).
  let originX = $state('85%');
  $effect(() => {
    if (!app.soundsOpen || !card) return;
    const b = document.getElementById('sounds-button')?.getBoundingClientRect();
    const c = card.getBoundingClientRect();
    if (b && c.width) originX = `${Math.round(b.left + b.width / 2 - c.left)}px`;
  });

  // A sound taken off the card takes its details with it.
  $effect(() => {
    if (shown && !app.recipe.sounds?.[shown]) shown = null;
  });

  const uses = (id: string) =>
    app.recipe.steps.filter((s) =>
      app.effect(s.effect)?.params.some((p) => p.kind === 'sound' && s.params[p.name] === id),
    ).length;

  const mb = (n: number) => `${Math.round(n / (1 << 20))} MB`;
  const khz = (r: number) => `${(r / 1000).toFixed(r % 1000 ? 1 : 0)} kHz`;
  const details = $derived(
    shown ? { id: shown, info: app.soundInfo[shown], users: app.soundUsers(shown) } : null,
  );

  function picked(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    for (const f of el.files ?? []) void app.addSoundFile(f);
    el.value = '';
  }
</script>

<div class="snds" class:open={app.soundsOpen} id="sounds-card" inert={!app.soundsOpen}>
  <div>
    <section class="card" bind:this={card} style:--x={originX} aria-label="Sounds">
      <div class="rows">
        {#each app.sounds as s, k (s.id)}
          {@const n = uses(s.id)}
          {@const info = app.soundInfo[s.id]}
          <button
            class="row"
            class:on={shown === s.id}
            style:--k={k}
            onclick={() => (shown = shown === s.id ? null : s.id)}
            aria-expanded={shown === s.id}
            title={s.name}
          >
            <span class="wave">
              {#if app.soundMissing(s.id)}
                <span class="missing"><AudioLinesOff size={20} strokeWidth={1.75} /></span>
              {:else}
                <Waveform peaks={info?.peaks} />
              {/if}
            </span>
            <span class="meta">
              <span class="n">{s.name}</span>
              <span class="d">
                {info ? clock(info.seconds) : app.soundMissing(s.id) ? 'missing' : ''}{info ? ' · ' : ''}{n
                  ? `${n} ${n === 1 ? 'jam' : 'jams'}`
                  : info
                    ? 'not used'
                    : ''}
              </span>
            </span>
          </button>
          {#if details?.id === s.id}
            <div class="details">
              <div class="dim">
                {#if details.info}
                  {khz(details.info.rate)}, adds {mb(details.info.size)} to a project.
                {:else if details.info === null}
                  Missing: add the file again to bring it back.
                {/if}
                {details.users ? `Used by ${details.users}` : 'Not used by any jam'}
              </div>
              {#if details.users}
                <div class="locked dim"><Lock size={15} strokeWidth={1.75} /> Remove: choose another sound in {details.users} first</div>
              {:else}
                <button class="remove" onclick={() => app.removeSound(details.id)}>Remove</button>
              {/if}
            </div>
          {/if}
        {/each}
        {#each app.soundsAdding as name, i (i)}
          <span class="row adding" style:--k={app.sounds.length + i} aria-label="Adding {name}">
            <span class="wave"><span class="line"></span></span>
            <span class="meta"><span class="n">{name}</span><span class="d">Reading…</span></span>
          </span>
        {/each}
        {#if !app.sounds.length && !app.soundsAdding.length}
          <p class="hint">Songs and recordings for jams such as the vocoder. MP3, M4A, FLAC, WAV or Ogg, up to 20 minutes.</p>
        {/if}
        <button class="add" style:--k={app.sounds.length + app.soundsAdding.length} onclick={() => input.click()}>
          <Plus size={18} strokeWidth={1.75} /> Add a sound
        </button>
      </div>
      <input bind:this={input} type="file" accept={SOUND_ACCEPT} multiple hidden onchange={picked} />
    </section>
  </div>
</div>

<style>
  /* The motion is the Pictures card's: rows ease open, a circle reveals. */
  .snds {
    display: grid;
    grid-template-rows: 0fr;
    margin-top: 0;
    transition:
      grid-template-rows 0.26s var(--ease-in),
      margin-top 0.26s var(--ease-in);
    --ease-out: cubic-bezier(0.32, 0.72, 0, 1);
    --ease-in: cubic-bezier(0.4, 0, 0.9, 0.6);
  }

  .snds.open {
    grid-template-rows: 1fr;
    margin-top: 12px;
    transition:
      grid-template-rows 0.38s var(--ease-out),
      margin-top 0.38s var(--ease-out);
  }

  .snds > div {
    overflow: hidden;
    min-height: 0;
  }

  .card {
    background: var(--card);
    border-radius: var(--radius-lg);
    padding: 10px;
    clip-path: circle(0 at var(--x, 85%) -18px);
    transition: clip-path 0.24s var(--ease-in);
  }

  .open .card {
    clip-path: circle(160% at var(--x, 85%) -18px);
    transition: clip-path 0.48s var(--ease-out);
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  /* A row settles in, each 45 ms after the one before. Room is left
     around it for the selection ring. */
  .row,
  .add {
    opacity: 0;
    transform: translateY(6px) scale(0.98);
    transition:
      opacity 0.12s ease,
      transform 0.12s ease;
  }

  .open .row,
  .open .add {
    opacity: 1;
    transform: none;
    transition:
      opacity 0.3s ease calc(120ms + var(--k) * 45ms),
      transform 0.42s var(--ease-out) calc(120ms + var(--k) * 45ms);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 0;
    padding: 8px;
    border: 0;
    border-radius: var(--radius);
    background: var(--fill);
    color: inherit;
    text-align: left;
    font-weight: 400;
  }

  .row.on {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .wave {
    flex: 1;
    min-width: 0;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .meta {
    flex: none;
    width: 112px;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .n {
    font-size: 0.88rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .d {
    font-size: 0.78rem;
    color: var(--fg-dim);
    font-variant-numeric: tabular-nums;
  }

  .missing {
    color: var(--warn);
    display: flex;
  }

  /* Decoding: a flat line breathing, no bytes to count. */
  .adding .line {
    width: 100%;
    height: 2px;
    border-radius: 1px;
    background: var(--accent);
    animation: breathe 1.4s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      opacity: 0.2;
    }
  }

  .add {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 44px;
    border: 1.5px dashed var(--line);
    border-radius: var(--radius);
    background: none;
    color: var(--accent);
  }

  .add:hover:not(:disabled) {
    background: var(--fill);
  }

  .hint {
    margin: 2px 4px 0;
    font-size: 0.85rem;
    color: var(--fg-dim);
    line-height: 1.35;
  }

  .details {
    padding: 0 4px 2px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 0.85rem;
  }

  .locked {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
  }

  .remove {
    align-self: flex-start;
    margin-top: 4px;
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    .snds,
    .snds.open,
    .card,
    .open .card,
    .row,
    .open .row,
    .add,
    .open .add {
      transition: none !important;
    }

    .adding .line {
      animation: none;
    }
  }
</style>
