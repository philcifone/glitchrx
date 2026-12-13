<script lang="ts">
  // Which picture gives the shapes and which the texture, for a jam with a
  // second picture (the vocoder's `shapes`, 0.10.0). In a vocoder these
  // are the modulator (the voice) and the carrier (the synth). The words
  // "photo" and "picture" alone read as the same thing, so each role shows
  // the picture that plays it, with the swap button between them. On a
  // swap the two thumbnails glide past each other (a FLIP animation), and
  // the role labels stay put. Reduced motion swaps them at once. With a
  // sound in the picture's place (0.10.0), its slot shows its waveform.
  import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
  import { flip } from 'svelte/animate';
  import { app } from '../lib/app.svelte';
  import * as api from '../lib/api';
  import { fadeIn } from '../lib/fade';
  import type { ParamInfo } from '../lib/types';
  import Waveform from './Waveform.svelte';

  let { uid, spec, value }: { uid: string; spec: ParamInfo; value: string | undefined } = $props();

  const step = $derived(app.step(uid));
  /** The picture this jam uses, if one is picked. */
  const pictureId = $derived.by(() => {
    const s = step;
    const name = s && app.effect(s.effect)?.params.find((p) => p.kind === 'picture')?.name;
    return (name && s?.params[name]) || '';
  });
  const shapesFrom = $derived(value ?? spec.default);

  type Slot = { key: string; name: string; src: string | null; peaks?: number[] };
  const photo = $derived<Slot>({
    key: 'photo',
    name: 'This photo',
    src: app.doc ? `/api/docs/${encodeURIComponent(app.doc.id)}/thumb` : null,
  });
  /** The sound in the picture's place, when the jam is on Sound. */
  const soundId = $derived.by(() => {
    const name = app.soundParam(step);
    return (step && name && step.params[name]) || '';
  });
  const onSound = $derived(!!step && app.inputOf(step) === 'sound');
  const picture = $derived<Slot>(
    onSound
      ? {
          key: 'picture',
          name: soundId ? (app.recipe.sounds?.[soundId] ?? 'Sound') : 'No sound yet',
          src: null,
          peaks: soundId && !app.soundMissing(soundId) ? (app.soundInfo[soundId]?.peaks ?? []) : undefined,
        }
      : {
          key: 'picture',
          name: pictureId ? (app.recipe.pictures?.[pictureId] ?? 'Picture') : 'No picture yet',
          src: pictureId && !app.pictureMissing(pictureId) ? api.pictureThumbUrl(pictureId) : null,
        },
  );
  /** Left is Shapes, right is Texture. */
  const order = $derived(shapesFrom === 'picture' ? [picture, photo] : [photo, picture]);

  const reduced = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  function swap() {
    const next = shapesFrom === 'picture' ? 'photo' : 'picture';
    app.setParam(uid, spec.name, next === spec.default ? null : next);
  }
</script>

<div class="roles" role="group" aria-label="Shapes and texture">
  <span class="role">Shapes</span>
  <span class="role right">Texture</span>
  <div class="slots">
    {#each order as o (o.key)}
      <div class="slot" animate:flip={{ duration: reduced ? 0 : 420, easing: (t) => 1 - Math.pow(1 - t, 3) }}>
        <span class="thumb" class:empty={!o.src && !o.peaks} class:sound={!!o.peaks}>
          {#if o.src}<img src={o.src} alt="" decoding="async" use:fadeIn />{:else if o.peaks}<Waveform peaks={o.peaks} bars={14} />{/if}
        </span>
        <span class="name" title={o.name}>{o.name}</span>
      </div>
    {/each}
    <button
      class="swap"
      onclick={swap}
      title="Swap: let the {shapesFrom === 'picture' ? 'photo' : onSound ? 'sound' : 'picture'} give the shapes"
      aria-label="Swap shapes and texture"
    >
      <ArrowLeftRight size={18} strokeWidth={1.75} />
    </button>
  </div>
</div>

<style>
  /* Two columns, Shapes and Texture, with the swap button in the gap. */
  .roles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    row-gap: 4px;
    column-gap: 52px;
  }

  /* Named as the other settings are. */
  .role {
    font-size: 0.9rem;
    font-weight: 500;
  }

  .role.right {
    text-align: right;
  }

  .slots {
    grid-column: 1 / -1;
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: 52px;
  }

  /* A thumbnail and its name; the right one mirrored, name inward. */
  .slot {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 6px;
    border-radius: var(--radius);
    background: var(--fill);
  }

  .slot:nth-child(2) {
    flex-direction: row-reverse;
    text-align: right;
  }

  .thumb {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--fill-strong);
  }

  .thumb.empty {
    border: 1.5px dashed var(--line);
    background: none;
  }

  .thumb.sound {
    padding: 7px 4px;
  }

  .thumb img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .name {
    font-size: 0.85rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Centered in the gap between the two: a raised round button (a
     hairline and a shadow, as the swap in Apple Maps' directions), so it
     reads as something to press. */
  .swap {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    width: 40px;
    height: 40px;
    min-height: 0;
    padding: 0;
    border-radius: 50%;
    background: var(--card);
    box-shadow:
      0 0 0 1px var(--line),
      0 1px 4px rgb(0 0 0 / 0.14);
    color: var(--accent);
  }

  .swap:hover:not(:disabled) {
    background: var(--card);
    box-shadow:
      0 0 0 1px var(--accent),
      0 1px 4px rgb(0 0 0 / 0.14);
  }

  .swap:active:not(:disabled) {
    transform: translate(-50%, -50%) scale(0.94);
  }
</style>
