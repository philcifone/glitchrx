<!-- RX-UI: a parameter's control, also in photoRx, drifted. -->
<script lang="ts">
  // Editor for one effect parameter, chosen by its kind:
  //   int / float  slider (log scale for wide ranges) + exact number
  //   choice       a segmented control when the options fit on one line
  //                (as drawings for wave shapes), a dropdown otherwise
  //                (Phil wants to see the options)
  //   set          a row of toggles (color dots for color ranges)
  //   size         text (rows, px, % or bytes) + log slider for rows, px and %
  //   region       one two-handle slider while both ends are percents, + text;
  //                dragging draws the band on the preview
  //   curve        a curve editor (CurveField) + text
  //   picture      the setlist's pictures as thumbnails to pick from, and a +
  //                that adds one (the Open dialog as Add Picture, 0.10.0)
  //   sound        the setlist's sounds as waveforms to pick from, and a +
  //                that adds one from this device (0.10.0)
  // A jam with a sound has its `start` as a slider over the sound's length.
  // Sliders update the preview live and record one history entry on release.
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Plus from '@lucide/svelte/icons/plus';
  import * as api from '../lib/api';
  import { fadeIn } from '../lib/fade';
  import { app } from '../lib/app.svelte';
  import { hold } from 'rx-ui/hold';
  import { percentScale, pxScale, rowsScale, SLIDER_STEPS, sliderScale } from 'rx-ui/slider';
  import type { ParamInfo } from '../lib/types';
  import DualRange from 'rx-ui/DualRange.svelte';
  import VocoderRoles from './VocoderRoles.svelte';
  import RangeInput from './RangeInput.svelte';
  import CurveField from './CurveField.svelte';
  import SetField from './SetField.svelte';
  import { DRAWINGS, drawn } from '../lib/waves';
  import { mixed } from '../lib/tabs';
  import { clock, SOUND_ACCEPT } from '../lib/sounds';
  import Waveform from './Waveform.svelte';

  let {
    uid,
    spec,
    value,
    bare = false,
    label,
    help,
    targets,
    labels = [],
  }: {
    uid: string;
    spec: ParamInfo;
    value: string | undefined;
    /** Without its name row: a picker under the Second input switch. */
    bare?: boolean;
    /** The name shown, when not the parameter's own (a tab's `hue` for `reds_hue`). */
    label?: string;
    /** The help line, when not the parameter's own. */
    help?: string;
    /** Several settings edited together (Hue and saturation's colors), with
     *  their tabs' names for the help line; `spec` is the first's. */
    targets?: string[];
    labels?: string[];
  } = $props();

  /** The settings this field sets: one, or several alike. */
  const names = $derived(targets?.length ? targets : [spec.name]);
  /** Several with different values: the field reads "mixed" (option 2A). */
  const mix = $derived.by(() => {
    if (names.length < 2) return null;
    const m = mixed(names, labels, spec, app.step(uid)?.params ?? {});
    return m.value === null ? m : null;
  });
  const text = $derived(names.length > 1 ? (mix ? spec.default : (app.step(uid)?.params[names[0]] ?? spec.default)) : (value ?? spec.default));
  const overridden = $derived(names.length > 1 ? names.some((n) => app.step(uid)?.params[n] !== undefined) : value !== undefined);
  const shownHelp = $derived(mix ? mix.each : (help ?? spec.help));
  const id = $derived(`${uid}-${spec.name}`);
  /** Its name held: the picture (and the control) show the default. */
  const peeking = $derived(app.peek?.uid === uid && app.peek.name === spec.name);

  /** The help line shows in full after a tap; one line (cut short) otherwise. */
  let helpOpen = $state(false);

  const numeric = $derived(spec.kind === 'int' || spec.kind === 'float');
  const scale = $derived(numeric ? sliderScale(spec.min ?? 0, spec.max ?? 1, spec.kind === 'int') : null);

  /** Live update while dragging; history is recorded on `change`. */
  const live = (v: string) => (names.length > 1 ? app.setParams(uid, names, v, false) : app.setParam(uid, spec.name, v, false));
  const set = (v: string | null) => (names.length > 1 ? app.setParams(uid, names, v, true) : app.setParam(uid, spec.name, v, true));

  /**
   * Apply a typed value, then show the canonical one. Without the reset, a
   * field could keep showing text that was rejected or normalized (an
   * invalid number reads as "" and falls back to the default), because the
   * bound value itself did not change.
   */
  function commitField(el: HTMLInputElement) {
    if (el.type === 'number' && el.value === '' && el.validity.badInput) {
      el.value = text; // not a number: keep the current value
      return;
    }
    set(el.value);
    el.value = text;
  }

  // Size: a value in rows or percent gets a log slider in that unit.
  const pct = (s: string) => {
    const m = /^\s*([\d.]+)\s*%\s*$/.exec(s);
    return m ? Number(m[1]) : null;
  };
  const pxs = (s: string) => {
    const m = /^\s*(\d+)\s*px\s*$/.exec(s);
    return m ? Number(m[1]) : null;
  };
  const rows = (s: string) => {
    const m = /^\s*([\d.]+)\s*rows?\s*$/.exec(s);
    return m ? Number(m[1]) : null;
  };
  const sizeSlider = $derived.by(() => {
    if (spec.kind !== 'size') return null;
    const p = pct(text);
    // The default gets a tick only when it is in the same unit.
    if (p !== null) {
      const d = pct(spec.default);
      return { scale: percentScale, value: p, unit: '%', dflt: d === null ? null : Math.round(percentScale.toSlider(d)) };
    }
    const x = pxs(text);
    if (x !== null) {
      const d = pxs(spec.default);
      return { scale: pxScale, value: x, unit: 'px', dflt: d === null ? null : Math.round(pxScale.toSlider(d)) };
    }
    const r = rows(text);
    if (r !== null) {
      const d = rows(spec.default);
      return { scale: rowsScale, value: r, unit: 'rows', dflt: d === null ? null : Math.round(rowsScale.toSlider(d)) };
    }
    return null;
  });

  /**
   * Choices as a segmented control when they fit a phone's card: a few
   * short words, or up to five drawings. Longer lists keep the dropdown.
   * The numbers are mirrored by the core's `every_choice_fits_the_tabs`
   * test (effects/mod.rs); change both together.
   */
  const pictures = $derived(drawn(spec.choices ?? []));
  const segmented = $derived.by(() => {
    const c = spec.choices ?? [];
    return spec.kind === 'choice' && c.length <= 5 && (pictures || c.join('').length <= 28);
  });

  /** Whether the field shows a slider (which resets with a double tap). */
  const hasSlider = $derived((numeric && scale !== null) || sizeSlider !== null);

  /** Live value from a slider position; the default exactly when on its tick. */
  function slide(p: number, dflt: number | null, value: () => string) {
    live(p === dflt ? spec.default : value());
  }

  // Region: START:END with both ends in percent gets two sliders.
  const region = $derived.by(() => {
    if (spec.kind !== 'region') return null;
    const [a, b] = text.split(':');
    const s = pct(a ?? '');
    const e = pct(b ?? '');
    return s === null || e === null ? null : { s, e };
  });

  /** Live region change from a handle; the preview draws the band. */
  function dragRegion(s: number, e: number) {
    app.showRegion(s, e);
    live(`${s}%:${e}%`);
  }

  function endRegion() {
    app.commit();
    app.hideRegion();
  }

  /** Which of the photo and the jam's picture plays which part (the
   *  vocoder's `shapes`): shown as the two pictures, with a swap. */
  const roles = $derived(spec.kind === 'choice' && (spec.choices ?? []).join('|') === 'photo|picture');

  // Sounds (0.10.0). The jam's sound, if it takes one, for its `start`.
  const step = $derived(app.step(uid));
  const soundName = $derived(app.soundParam(step));
  const soundId = $derived((soundName && step?.params[soundName]) || '');
  /** `start` over the sound's length, shown as a clock. */
  const soundStart = $derived(spec.kind === 'float' && spec.name === 'start' && !!soundName);
  const soundSeconds = $derived(Math.max(1, Math.floor(app.soundInfo[soundId]?.seconds ?? spec.max ?? 1)));
  let soundInput = $state<HTMLInputElement>();

  function pickedSound(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    const f = el.files?.[0];
    if (f) void app.addSoundFile(f, uid);
    el.value = '';
  }
</script>

<div class="field">
  {#if roles}
    <VocoderRoles {uid} {spec} {value} />
  {:else}
  {#if !bare}
  <div class="top">
    <!-- Hold the name to see the picture with this setting at its
         default; let go for the value again (a peek, not a change). -->
    <label
      for={id}
      title={`${shownHelp}\nHold to see the default`}
      class:peeking
      class:moved={overridden || peeking}
      {@attach hold(() => app.peekDefault(uid, spec.name), { onend: () => app.endPeek() })}
    >{label ?? spec.name}</label>
    <!-- Cut to one line to keep the card short; a tap shows all of it
         (phones have no hover for the title). -->
    <button
      type="button"
      class="help dim"
      class:open={helpOpen}
      onclick={() => (helpOpen = !helpOpen)}
      aria-expanded={helpOpen}
      title={shownHelp}
    >
      {shownHelp}
    </button>
    <!-- Sliders reset with a double tap (D-55), so only fields without
         one get a reset button. It stays when at the default (dimmed), so
         the row never changes height. -->
    {#if soundStart}
      <span class="clock">{clock(Number(text))}</span>
    {:else if !hasSlider}
      <button
        class="icon reset"
        onclick={() => set(null)}
        disabled={!overridden}
        title={spec.kind === 'picture' ? 'No picture' : `Back to the default (${spec.default})`}
        aria-label="Reset {spec.name}"
      >
        <RotateCcw size={14} strokeWidth={2} />
      </button>
    {/if}
  </div>
  {/if}

  {#if soundStart}
    <!-- Whole seconds along the sound; a double tap goes back to its start. -->
    <RangeInput
      pos={(Math.min(Number(text), soundSeconds) / soundSeconds) * SLIDER_STEPS}
      defaultPos={0}
      label="{spec.name} slider"
      oninput={(p) => live(p === 0 ? spec.default : String(Math.round((p / SLIDER_STEPS) * soundSeconds)))}
      onchange={() => app.commit()}
      onreset={() => set(null)}
    />
  {:else if numeric && scale}
    {@const dflt = Math.round(scale.toSlider(Number(spec.default)))}
    <div class="ctl">
      <RangeInput
        pos={scale.toSlider(Number(text))}
        defaultPos={dflt}
        label="{spec.name} slider"
        oninput={(p) => slide(p, dflt, () => String(scale.fromSlider(p)))}
        onchange={() => app.commit()}
        onreset={() => set(null)}
      />
      <input
        {id}
        class="num"
        type="number"
        value={mix ? '' : text}
        placeholder={mix ? 'mixed' : undefined}
        min={spec.min}
        max={spec.max}
        step={spec.kind === 'int' ? 1 : 0.01}
        onchange={(e) => commitField(e.currentTarget)}
      />
    </div>
  {:else if spec.kind === 'choice' && segmented}
    <div class="segmented choice" role="radiogroup" aria-label={spec.name}>
      {#each spec.choices ?? [] as c (c)}
        <button
          role="radio"
          aria-checked={text === c}
          aria-label={pictures ? c : undefined}
          title={pictures ? c : undefined}
          class:on={text === c}
          onclick={() => set(c === spec.default ? null : c)}
        >
          {#if pictures}
            <svg class="wave" viewBox="0 0 24 24" aria-hidden="true"><path d={DRAWINGS[c]} /></svg>
          {:else}{c}{/if}
        </button>
      {/each}
    </div>
  {:else if spec.kind === 'choice'}
    <select {id} value={text} onchange={(e) => set(e.currentTarget.value)}>
      {#each spec.choices ?? [] as c (c)}<option value={c}>{c}</option>{/each}
    </select>
  {:else if spec.kind === 'set'}
    <SetField {id} options={spec.choices ?? []} {text} onchange={(v) => set(v)} />
  {:else if spec.kind === 'size'}
    <div class="ctl">
      {#if sizeSlider}
        {@const sl = sizeSlider}
        <RangeInput
          pos={sl.scale.toSlider(sl.value)}
          defaultPos={sl.dflt}
          label="{spec.name} slider"
          oninput={(p) => slide(p, sl.dflt, () => `${sl.scale.fromSlider(p)}${sl.unit}`)}
          onchange={() => app.commit()}
          onreset={() => set(null)}
        />
      {/if}
      <input
        {id}
        class="num"
        type="text"
        value={text}
        onchange={(e) => commitField(e.currentTarget)}
        spellcheck="false"
        autocomplete="off"
      />
    </div>
  {:else if spec.kind === 'curve' || spec.kind === 'eq-curve'}
    <CurveField {uid} {text} eq={spec.kind === 'eq-curve'} oninput={live} onchange={(v) => set(v)} />
    <input
      {id}
      class="num wide"
      type="text"
      value={text}
      onchange={(e) => commitField(e.currentTarget)}
      spellcheck="false"
      autocomplete="off"
      aria-label="{spec.name} as text"
    />
  {:else if spec.kind === 'picture'}
    <div class="pick" role="radiogroup" aria-label={spec.name}>
      {#each app.pictures as p (p.id)}
        <button
          role="radio"
          class="pic"
          aria-checked={text === p.id}
          class:on={text === p.id}
          onclick={() => set(p.id)}
          title={p.name}
          aria-label={p.name}
        >
          {#if !app.pictureMissing(p.id)}
            <img src={api.pictureThumbUrl(p.id)} alt="" decoding="async" use:fadeIn />
          {/if}
        </button>
      {/each}
      <button class="add raised" onclick={() => app.askForPicture(uid)} title="Add a picture for this jam" aria-label="Add a picture">
        <Plus size={20} strokeWidth={1.75} />
      </button>
    </div>
    {#if !text}
      <p class="warn">Choose a picture. Until then this jam changes nothing.</p>
    {:else if app.pictureMissing(text)}
      <p class="warn">
        Picture missing: {app.recipe.pictures?.[text] ?? text.slice(7, 19)}. Add it again to restore this jam exactly.
      </p>
    {/if}
  {:else if spec.kind === 'sound'}
    <div class="pick" role="radiogroup" aria-label={spec.name}>
      {#each app.sounds as s (s.id)}
        <button
          role="radio"
          class="snd raised"
          aria-checked={text === s.id}
          class:on={text === s.id}
          onclick={() => set(s.id)}
          title={s.name}
          aria-label={s.name}
        >
          {#if !app.soundMissing(s.id)}<Waveform peaks={app.soundInfo[s.id]?.peaks} bars={40} />{/if}
        </button>
      {/each}
      {#each app.soundsAdding as name, i (i)}
        <span class="snd adding" aria-label="Adding {name}"></span>
      {/each}
      <button class="add raised" onclick={() => soundInput?.click()} title="Add a sound for this jam" aria-label="Add a sound">
        <Plus size={20} strokeWidth={1.75} />
      </button>
      <input bind:this={soundInput} type="file" accept={SOUND_ACCEPT} hidden onchange={pickedSound} />
    </div>
    {#if !text}
      <p class="warn">Choose a sound. Until then this jam uses its picture, if it has one.</p>
    {:else if app.soundMissing(text)}
      <p class="warn">
        Sound missing: {app.recipe.sounds?.[text] ?? text.slice(7, 19)}. Add it again to restore this jam exactly.
      </p>
    {:else if app.soundInfo[text]}
      <p class="dim small">{app.recipe.sounds?.[text]}, {clock(app.soundInfo[text]!.seconds)}</p>
    {/if}
  {:else if spec.kind === 'region'}
    <div class="ctl">
      {#if region}
        {@const r = region}
        <DualRange
          lo={r.s}
          hi={r.e}
          labelLo="region start (percent from the top)"
          labelHi="region end (percent from the top)"
          oninput={dragRegion}
          onchange={endRegion}
        />
      {/if}
      <input
        {id}
        class="num"
        type="text"
        value={text}
        onchange={(e) => commitField(e.currentTarget)}
        spellcheck="false"
        autocomplete="off"
      />
    </div>
  {/if}
  {/if}
</div>

<style>
  /* The picture picker: the setlist's pictures, then a + to add one.
     12px apart with the ring 3px out, so a picked one's ring sits in the
     gap and never touches its neighbor or the +. */
  .pick {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
    padding: 4px;
  }

  .pick button {
    width: 44px;
    height: 44px;
    padding: 0;
    flex: none;
  }

  /* A photo casts a shadow and is never shaded; picked, a ring. */
  .pick .pic {
    border-radius: 9px;
    background: var(--fill);
    box-shadow: var(--cast);
    overflow: hidden;
  }

  .pick .pic.on {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
    overflow: visible;
  }

  /* A sound: a key with its waveform on it, tinted when picked, wider than
     a picture's square. */
  .pick .snd {
    width: 84px;
    padding: 0 6px;
    display: flex;
    align-items: center;
  }

  .pick .snd :global(.waveform) {
    height: 28px;
  }

  .pick .snd.adding {
    height: 44px;
    border-radius: 9px;
    background: var(--fill);
    animation: breathe 1.4s ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      opacity: 0.4;
    }
  }

  .clock {
    margin-left: auto;
    font-size: 0.85rem;
    color: var(--fg-dim);
    font-variant-numeric: tabular-nums;
  }

  .small {
    margin: 0;
    font-size: 0.8rem;
  }

  .pick img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: 9px;
    display: block;
  }

  .pick .add {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
  }

  .warn {
    margin: 2px 0 0;
    color: var(--warn);
    font-size: 0.85rem;
  }

  /* A wave drawing in a tab: Lucide's stroke, the text's color. */
  .wave {
    display: block;
    width: 26px;
    height: 22px;
    margin: 0 auto;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .top {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  label {
    font-size: 0.9rem;
    font-weight: 500;
    text-transform: capitalize;
    /* Held for a peek: no text selection or callout under the finger. */
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
    transition: color 0.15s ease;
  }

  /* A setting away from its default can be held for a peek. */
  label.moved {
    cursor: pointer;
  }

  label.peeking {
    color: var(--accent);
  }

  .help {
    flex: 1;
    min-width: 0;
    /* Plain text, not a button look; a block, since the ellipsis does not
       work in the flex box buttons get by default. */
    display: block;
    min-height: 0;
    appearance: none;
    background: none;
    border: 0;
    border-radius: 0;
    padding: 0;
    margin: 0;
    font-weight: 400;
    font: inherit;
    font-size: 0.75rem;
    color: var(--fg-dim);
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .help:hover {
    background: none;
  }

  .help.open {
    white-space: normal;
    overflow: visible;
  }

  .reset:disabled {
    opacity: 0.3;
  }

  .reset {
    min-height: 24px;
    min-width: 24px;
    padding: 3px;
    align-self: center;
  }

  .ctl {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* Every option in view, the card's width. */
  .choice {
    display: flex;
    width: 100%;
  }

  .choice button {
    flex: 1;
    min-width: 0;
    padding-left: 2px;
    padding-right: 2px;
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }

  .num {
    width: 8ch;
    flex: none;
    text-align: right;
  }

  /* A curve's text form, for exact or pasted values. */
  .num.wide[type='text'] {
    width: 100%;
    text-align: left;
    font-size: 0.8rem;
  }

  .num[type='text'] {
    width: 10ch;
  }

  @media (pointer: coarse) {
    .reset {
      min-height: 32px;
      min-width: 32px;
    }
  }
</style>
