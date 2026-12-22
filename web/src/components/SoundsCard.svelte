<script lang="ts">
  // The Sounds card (0.10.0): the setlist's sounds, which jams such as the
  // vocoder can use in place of a second picture. It opens out of the
  // Sounds button in the Source card the way the Pictures card does (see
  // PicturesCard.svelte for the motion), and the two take turns.
  //
  // Each sound is a row, not a tile, since a waveform needs width: the
  // waveform on its small sunk screen, then its name and length. The card
  // is a list like the folders' (`.listcard`), a row sunk in while open.
  // Tapping a row shows its details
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
      <ul class="listcard">
        {#each app.sounds as s, k (s.id)}
          {@const n = uses(s.id)}
          {@const info = app.soundInfo[s.id]}
          <li class="row lrow" class:on={shown === s.id} style:--k={k}>
          <button
            class="open bare"
            onclick={() => (shown = shown === s.id ? null : s.id)}
            aria-expanded={shown === s.id}
            title={s.name}
          >
            <span class="wave screen">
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
                <button class="button remove" onclick={() => app.removeSound(details.id)}>Remove</button>
              {/if}
            </div>
          {/if}
          </li>
        {/each}
        {#each app.soundsAdding as name, i (i)}
          <li class="row lrow" style:--k={app.sounds.length + i} aria-label="Adding {name}">
            <span class="open adding">
              <span class="wave screen"><span class="line"></span></span>
              <span class="meta"><span class="n">{name}</span><span class="d">Reading…</span></span>
            </span>
          </li>
        {/each}
        {#if !app.sounds.length && !app.soundsAdding.length}
          <li class="hint">Songs and recordings for jams such as the vocoder. MP3, M4A, FLAC, WAV or Ogg, up to 20 minutes.</li>
        {/if}
        <li class="row lrow" style:--k={app.sounds.length + app.soundsAdding.length}>
          <button class="open bare add" onclick={() => input.click()}><Plus size={18} strokeWidth={1.75} /> Add a sound</button>
        </li>
      </ul>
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

  /* It clips while easing open; the margins and as much padding leave the
     card's shadow its room, at the foot only while open (shut, the row must
     come down to nothing). */
  .snds > div {
    overflow: hidden;
    min-height: 0;
    margin: 0 -12px;
    padding: 0 12px;
    transition:
      margin-bottom 0.26s var(--ease-in),
      padding-bottom 0.26s var(--ease-in);
  }

  .snds.open > div {
    margin-bottom: -14px;
    padding-top: 1px;
    padding-bottom: 14px;
  }

  .card {
    clip-path: circle(0 at var(--x, 85%) -18px);
    transition: clip-path 0.24s var(--ease-in);
  }

  .open .card {
    clip-path: circle(160% at var(--x, 85%) -18px);
    transition: clip-path 0.48s var(--ease-out);
  }

  /* A row settles in, each 45 ms after the one before. */
  .row {
    opacity: 0;
    transform: translateY(6px);
    transition:
      opacity 0.12s ease,
      transform 0.12s ease;
  }

  .open .row {
    opacity: 1;
    transform: none;
    transition:
      opacity 0.3s ease calc(120ms + var(--k) * 45ms),
      transform 0.42s var(--ease-out) calc(120ms + var(--k) * 45ms);
  }

  .row > .open {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 8px 14px;
    text-align: left;
  }

  .wave {
    flex: 1;
    min-width: 0;
    height: 36px;
    padding: 2px 6px;
    border-radius: 6px;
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

  .row > .add {
    justify-content: center;
    gap: 8px;
    min-height: 44px;
    color: var(--accent);
    font-weight: 500;
  }

  .hint {
    padding: 12px 14px;
    font-size: 0.85rem;
    color: var(--fg-dim);
    line-height: 1.35;
  }

  .details {
    padding: 0 14px 10px;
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
    .snds > div,
    .card,
    .open .card,
    .row,
    .open .row {
      transition: none !important;
    }

    .adding .line {
      animation: none;
    }
  }
</style>
