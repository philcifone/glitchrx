<script lang="ts">
  // The Pictures card (0.10.0): the setlist's other pictures, which jams
  // such as the vocoder pick from. It opens out of the images button in
  // the Source card: the row eases open (grid rows 0fr to 1fr), a circle
  // grows from under the button to reveal the card (clip-path), and the
  // tiles settle in one after another. Folding runs it all back at once,
  // quicker, on the ease-in curve. With reduced motion it simply appears.
  //
  // A tile's badge counts the jams using its picture. Tapping a tile shows
  // its details and Remove, which waits until no jam uses it.
  import Plus from '@lucide/svelte/icons/plus';
  import Lock from '@lucide/svelte/icons/lock';
  import ImageOff from '@lucide/svelte/icons/image-off';
  import { app } from '../lib/app.svelte';
  import * as api from '../lib/api';
  import { fadeIn } from '../lib/fade';

  let card: HTMLElement;
  /** The tile whose details show. */
  let shown = $state<string | null>(null);

  // The circle grows from under the images button: its centre, across the
  // card, measured each time the card opens (the panel's width can change).
  let originX = $state('85%');
  $effect(() => {
    if (!app.picturesOpen || !card) return;
    const b = document.getElementById('pictures-button')?.getBoundingClientRect();
    const c = card.getBoundingClientRect();
    if (b && c.width) originX = `${Math.round(b.left + b.width / 2 - c.left)}px`;
  });

  // A picture taken off the card takes its details with it.
  $effect(() => {
    if (shown && !app.recipe.pictures?.[shown]) shown = null;
  });

  const uses = (id: string) =>
    app.recipe.steps.filter((s) =>
      app.effect(s.effect)?.params.some((p) => p.kind === 'picture' && s.params[p.name] === id),
    ).length;

  const mb = (n: number) => `${(n / (1 << 20)).toFixed(1)} MB`;
  const details = $derived(shown ? { id: shown, name: app.recipe.pictures?.[shown] ?? '', info: app.pictureInfo[shown], users: app.pictureUsers(shown) } : null);
</script>

<div class="pics" class:open={app.picturesOpen} id="pictures-card" inert={!app.picturesOpen}>
  <div>
    <section class="card" bind:this={card} style:--x={originX} aria-label="Pictures">
      <div class="tray">
        {#each app.pictures as p, k (p.id)}
          {@const n = uses(p.id)}
          <button
            class="tile"
            class:on={shown === p.id}
            style:--k={k}
            onclick={() => (shown = shown === p.id ? null : p.id)}
            title={p.name}
            aria-expanded={shown === p.id}
          >
            <span class="thumb">
              {#if app.pictureMissing(p.id)}
                <span class="missing"><ImageOff size={20} strokeWidth={1.75} /></span>
              {:else}
                <img src={api.pictureThumbUrl(p.id)} alt="" decoding="async" use:fadeIn />
              {/if}
              {#if n}<span class="badge" aria-label="used by {n} {n === 1 ? 'jam' : 'jams'}">{n}</span>{/if}
            </span>
            <small>{p.name}</small>
          </button>
        {/each}
        {#each { length: app.picturesAdding } as _, i (i)}
          <span class="tile adding" style:--k={app.pictures.length + i} aria-label="Adding a picture">
            <span class="thumb"><svg viewBox="0 0 36 36" aria-hidden="true"><circle cx="18" cy="18" r="13" /></svg></span>
            <small>Adding</small>
          </span>
        {/each}
        <!-- The tile settles in and the key inside it goes down: both are
             transforms, so they need an element each. -->
        <span class="tile add" style:--k={app.pictures.length + app.picturesAdding}>
          <button class="raised" onclick={() => app.askForPicture()} title="Add a picture" aria-label="Add a picture"><Plus size={22} strokeWidth={1.75} /></button>
          <small aria-hidden="true">Add</small>
        </span>
        {#if !app.pictures.length && !app.picturesAdding}
          <p class="hint">Pictures for jams that use a second one, like the vocoder.</p>
        {/if}
      </div>
      {#if details}
        <div class="details">
          <div class="name">{details.name}</div>
          <div class="dim">
            {#if details.info}
              {details.info.width}×{details.info.height}, {mb(details.info.size)}.
            {:else if details.info === null}
              Missing: add the file again to bring it back.
            {/if}
            {details.users ? `Used by ${details.users}` : 'Not used by any jam'}
          </div>
          {#if details.users}
            <div class="locked dim"><Lock size={15} strokeWidth={1.75} /> Remove: choose another picture in {details.users} first</div>
          {:else}
            <button class="button remove" onclick={() => app.removePicture(details.id)}>Remove</button>
          {/if}
        </div>
      {/if}
    </section>
  </div>
</div>

<style>
  /* The row's height eases open: grid rows from 0fr to 1fr. */
  .pics {
    display: grid;
    grid-template-rows: 0fr;
    margin-top: 0;
    transition:
      grid-template-rows 0.26s var(--ease-in),
      margin-top 0.26s var(--ease-in);
    --ease-out: cubic-bezier(0.32, 0.72, 0, 1);
    --ease-in: cubic-bezier(0.4, 0, 0.9, 0.6);
  }

  .pics.open {
    grid-template-rows: 1fr;
    margin-top: 12px;
    transition:
      grid-template-rows 0.38s var(--ease-out),
      margin-top 0.38s var(--ease-out);
  }

  /* It clips while easing open; the margins and as much padding leave the
     card's shadow its room, at the foot only while open (shut, the row must
     come down to nothing). */
  .pics > div {
    overflow: hidden;
    min-height: 0;
    margin: 0 -12px;
    padding: 0 12px;
    transition:
      margin-bottom 0.26s var(--ease-in),
      padding-bottom 0.26s var(--ease-in);
  }

  .pics.open > div {
    margin-bottom: -14px;
    padding-top: 1px;
    padding-bottom: 14px;
  }

  /* Revealed by a circle growing from under the button, just above the card. */
  .card {
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
    padding: 10px;
    clip-path: circle(0 at var(--x, 85%) -18px);
    transition: clip-path 0.24s var(--ease-in);
  }

  .open .card {
    clip-path: circle(160% at var(--x, 85%) -18px);
    transition: clip-path 0.48s var(--ease-out);
  }

  .tray {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: flex-start;
  }

  /* The tiles settle in, each 45 ms after the one before. */
  /* A column: the global button style is a row (inline-flex), which put
     the name beside the thumbnail and squeezed it. */
  .tile {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 0;
    width: 58px;
    min-height: 0;
    padding: 0;
    background: none;
    border: 0;
    border-radius: var(--radius);
    text-align: center;
    color: inherit;
    opacity: 0;
    transform: translateY(6px) scale(0.94);
    transition:
      opacity 0.12s ease,
      transform 0.12s ease;
  }

  .open .tile {
    opacity: 1;
    transform: none;
    transition:
      opacity 0.3s ease calc(120ms + var(--k) * 45ms),
      transform 0.42s var(--ease-out) calc(120ms + var(--k) * 45ms);
  }

  .thumb {
    flex: none;
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 58px;
    height: 58px;
    border-radius: var(--radius);
    background: var(--fill);
    box-shadow: var(--cast); /* a photo casts a shadow and is never shaded */
  }

  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: var(--radius);
  }

  /* No filled hover from the global button: the thumbnail is the button. */
  .tile:hover:not(:disabled) {
    background: none;
  }

  .tile.on .thumb {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .tile small {
    display: block;
    font-size: 0.8rem;
    color: var(--fg-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 3px;
  }

  /* How many jams use it. */
  .badge {
    position: absolute;
    top: -5px;
    right: -5px;
    min-width: 18px;
    height: 18px;
    border-radius: 9px;
    padding: 0 4px;
    background: var(--accent);
    color: var(--accent-fg);
    font-size: 11px;
    line-height: 18px;
    font-weight: 600;
  }

  .missing {
    color: var(--warn);
    display: flex;
  }

  .add button {
    width: 58px;
    height: 58px;
    padding: 0;
    color: var(--accent);
  }

  /* Uploading: a dimmed tile with a turning ring (no byte count to show). */
  .adding .thumb {
    opacity: 0.7;
  }

  .adding svg {
    width: 30px;
    height: 30px;
    fill: none;
    stroke: var(--accent);
    stroke-width: 3;
    stroke-dasharray: 40 82;
    stroke-linecap: round;
    animation: turn 1s linear infinite;
    transform-origin: center;
  }

  @keyframes turn {
    to {
      transform: rotate(360deg);
    }
  }

  .hint {
    align-self: center;
    flex: 1 1 160px;
    margin: 0;
    font-size: 0.85rem;
    color: var(--fg-dim);
    line-height: 1.35;
  }

  .details {
    margin-top: 10px;
    padding-top: 8px;
    border-top: var(--hairline);
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 0.9rem;
  }

  .details .name {
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .locked {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }

  .remove {
    align-self: flex-start;
    margin-top: 6px;
    color: var(--danger);
  }

  @media (prefers-reduced-motion: reduce) {
    .pics,
    .pics.open,
    .pics > div,
    .card,
    .open .card,
    .tile,
    .open .tile {
      transition: none !important;
    }

    .adding svg {
      animation: none;
    }
  }
</style>
