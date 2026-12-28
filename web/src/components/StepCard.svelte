<!-- RX-UI: a step's card, also in photoRx, drifted. -->
<script lang="ts">
  // One step of the recipe: header (icon, name, on/off)
  // and, when open, its parameters, sample settings, placement (always
  // shown: it is where most of the variety comes from), seed and
  // arrangement buttons.
  import Dices from '@lucide/svelte/icons/dices';
    import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Copy from '@lucide/svelte/icons/copy';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { app, CHANNELS_KEY, ENCODING_KEY, LAYOUT_KEY } from '../lib/app.svelte';
  import { layoutLabel } from '../lib/layout';
  import LayoutPicker from './LayoutPicker.svelte';
  import { iconFor } from '../lib/icons';
  import { tip } from 'rx-ui/hold';
  import { liftInto } from 'rx-ui/dragrows';
  import { thingName } from 'rx-ui/layers';
  import { keepStill, toTop } from 'rx-ui/scroll';
  import { paramShown, shakes, stepUsesSamples, usesSamples } from '../lib/palette';
  import { CHANNEL_CHOICES, channelName } from '../lib/channels';
  import type { Channels, StepState } from '../lib/types';
  import ParamField from './ParamField.svelte';
  import SecondInput from './SecondInput.svelte';
  import { BY_INPUT } from '../lib/sounds';
  import TabbedFields from './TabbedFields.svelte';
  import { tabbedNames } from '../lib/tabs';
  import BlendSection from './BlendSection.svelte';
  import CollageCard from 'rx-ui/CollageCard.svelte';
  import ShapeCard from 'rx-ui/ShapeCard.svelte';
  import TextCard from 'rx-ui/TextCard.svelte';
  import Toolbox from 'rx-ui/Toolbox.svelte';
  import Shuffle from '@lucide/svelte/icons/shuffle';
  import PullSection from './PullSection.svelte';
  import MaskToggle from 'rx-ui/MaskToggle.svelte';
  import MoreInfo from './MoreInfo.svelte';
  import { closeGap } from 'rx-ui/closegap';
  import { ticks } from '../lib/ticks';

  let { step, index }: { step: StepState; index: number } = $props();

  const info = $derived(app.effect(step.effect));
  const own = $derived(info?.params.filter((p) => !p.placement) ?? []);
  // Tabs that keep their own settings (Color balance, Hue and saturation,
  // Curves, Levels): their settings show a tab at a time, in TabbedFields;
  // the rest (Color balance's luminosity) stay ordinary fields.
  const tabbed = $derived(info?.tabs ? tabbedNames(info.tabs) : null);
  // Settings that apply in the step's current mode only (invert's channel
  // and threshold, D-84) hide in the others.
  /** A second input of either kind (the vocoder's picture or sound, 0.10.0):
   *  the one in use, whose picker and settings show. */
  const input = $derived(
    own.some((p) => p.kind === 'picture') && own.some((p) => p.kind === 'sound') ? app.inputOf(step) : null,
  );
  const fields = $derived(
    own.filter((p) => !tabbed?.has(p.name)).filter(
      (p) => paramShown(info!, p.name, step.params) && (!input || !BY_INPUT[p.name] || BY_INPUT[p.name] === input),
    ),
  );
  /** The notes for the values picked (invert: its mode's), for More info. */
  const picked = $derived(
    (info?.notes ?? []).filter(
      (n) => (step.params[n.param] ?? info?.params.find((p) => p.name === n.param)?.default) === n.value,
    ),
  );
  /** The encoding and channels apply: not to pixel effects, nor to invert's color modes. */
  const samples = $derived(stepUsesSamples(info, step.params));
  const placement = $derived(info?.params.filter((p) => p.placement) ?? []);
  /** Drawn by hand (pull): strokes take the place of placement and seed. */
  const drawn = $derived(!!info?.strokes);
  const seeded = $derived(app.seeded(step));
  const banded = $derived(app.banded(step));
  // Hits and length only mean something with bands on (D-56).
  const shownPlacement = $derived(placement.filter((p) => banded || (p.name !== 'hits' && p.name !== 'len')));
  const Icon = $derived(iconFor(step.effect));
  const encodings = $derived(app.config?.encodings ?? []);
  // Empty string = follow the recipe.
  const stepEncoding = $derived(step.params[ENCODING_KEY] ?? '');
  const stepChannels = $derived(step.params[CHANNELS_KEY] ?? '');
  const stepLayout = $derived(step.params[LAYOUT_KEY] ?? '');
  const opacity = $derived(app.opacity(step));
  /** Something in the Toolbox differs from a new jam's (which has no
   *  params of its own): an encoding or channels of its own, placement off
   *  its defaults. The seed does not count: every jam has its own. */
  const toolboxSet = $derived(
    !!stepEncoding ||
      !!stepChannels ||
      !!stepLayout ||
      (!drawn && placement.some((p) => step.params[p.name] !== undefined && step.params[p.name] !== p.default)),
  );
  // Open when first added. Collapsing is per card and not part of history;
  // the app keeps it, so it survives the cards being rebuilt (Edit mode).
  const open = $derived(!!app.opened[step.uid]);

  // Seed field edits are applied on change; typing is not live.
  let seedText = $state('');
  $effect(() => {
    seedText = step.seed;
  });

  /** Presses of Shake: each new count draws its icon anew, so its three
   *  flashes start over even while the last ones run. */
  let shaken = $state(0);
  function shake() {
    shaken++;
    app.shake(step.uid);
  }

  /** A key in the foot lights as it is pressed and goes out quickly. Lit while
   *  held by the CSS; from the click on by an animation, as Up and Down move
   *  the card in the page, which would cut a CSS transition short. */
  function glow(e: MouseEvent) {
    const key = (e.target as Element).closest('button');
    if (!key || key.classList.contains('shake')) return; // it flashes instead
    const lit = { color: getComputedStyle(key).getPropertyValue('--lamp'), filter: 'drop-shadow(0 0 3px currentColor) drop-shadow(0 0 7px currentColor)' };
    key.querySelector('svg')?.animate([lit, { ...lit, offset: 0.3 }, {}], { duration: 350, easing: 'ease-out' });
  }

  const glowing = (foot: HTMLElement) => {
    foot.addEventListener('click', glow);
    return () => foot.removeEventListener('click', glow);
  };

  let card: HTMLElement;
  /** Fold this card, or open it: the others fold, and it goes to the top. */
  function fold() {
    keepStill(card, () => app.toggleOpen(step.uid));
    if (open) toTop(card);
  }

  /** Delete this jam: its card slips away and the others close the gap. */
  function remove() {
    const li = card.closest<HTMLElement>('li');
    closeGap(li ? [li] : [], card.closest<HTMLElement>('.stack'), () => app.removeStep(step.uid));
  }
</script>

<!-- Text with `backticked` names set as code (the effects' write-ups). -->
{#snippet coded(text: string)}{#each ticks(text) as piece, i (i)}{#if piece.code}<code>{piece.text}</code>{:else}{piece.text}{/if}{/each}{/snippet}

<article bind:this={card} class:off={!step.enabled}>
  <!-- Held (not on the switch): Edit mode for the whole list, with this jam
       lifted there. -->
  <header {@attach liftInto({ kind: 'step', id: step.uid }, () => app.startEditingSteps(), '.toggle, .mask-toggle')}>
    <span class="n">{index + 1}</span>
    <button class="name" onclick={fold} aria-expanded={open} title={info?.summary}>
      <span class="glyph"><Icon size={18} strokeWidth={1.75} /></span>
      <!-- The number in Outfit: Young Serif's old-style 1 reads as "i". -->
      {#if step.name}
        <!-- A name of its own (D-82), with the effect's in grey. -->
        <span class="label serif">{step.name}</span><span class="effect">{app.effectLabel(step)}</span>
      {:else}
        <span class="label serif">{thingName(step) ?? step.effect}{#if app.stepNumber(step)}<span class="num">-{app.stepNumber(step)}</span>{/if}</span>
      {/if}
      {#if stepEncoding && samples}<span class="enc">{stepEncoding}</span>{/if}
      {#if stepLayout && samples}<span class="enc">{layoutLabel(stepLayout)}</span>{/if}
    </button>
    <!-- The badge is the mask's switch (D-75). -->
    {#if step.mask}
      <MaskToggle off={!!step.mask.off} what="this jam's mask" onclick={() => app.toggleMaskOff(step.uid)} />
    {/if}
    {#if opacity < 1}<span class="enc">{Math.round(opacity * 100)}%</span>{/if}
    <span class="grow"></span>
    <label class="toggle" title={step.enabled ? 'Turn this jam off' : 'Turn this jam on'}>
      <!-- A hardware key lying on its side, the switch's own size: the LED is
           lit while the step is on (~/.claude/patterns/keys.md). -->
      <button class="raised hk" class:lit={step.enabled} role="switch" aria-checked={step.enabled} aria-label="Enabled" onclick={() => app.toggleStep(step.uid)}>
        <i class="led"></i>
      </button>
    </label>
  </header>

  {#if open}
    <div class="body">
      {#if info}
        <section class="group">
          {#if input}<SecondInput uid={step.uid} />{/if}
          {#if step.effect === 'collage'}
            <!-- Its pieces and their copies, worked on on the photo. -->
            <CollageCard host={app} id={step.uid} disabled={!app.doc || !!app.cropping} />
          {/if}
          {#if step.text}
            <!-- Its words, which can be moved on the photo too. -->
            <TextCard text={step.text} color={step.text.color} onchange={(patch, done) => app.setText(step.uid, patch, done)} disabled={!app.doc || !!app.cropping} />
          {/if}
          {#if step.shape}
            <!-- And its shape. -->
            <ShapeCard shape={{ kind: 'shape', ...step.shape }} onchange={(it, done) => app.setThing(step.uid, it, done)} disabled={!app.doc || !!app.cropping} />
          {/if}
          {#if info.tabs}<TabbedFields {step} {info} />{/if}
          {#each fields as spec (spec.name)}
            <ParamField uid={step.uid} {spec} value={step.params[spec.name]} bare={!!input && (spec.kind === 'picture' || spec.kind === 'sound')} />
          {/each}
          <!-- What the effect does and how its settings play (2026-11-27):
               the same write-up as docs/effects.md, folded away. -->
          <MoreInfo>
            {@render coded(`${info.summary} ${info.details}`)}
            <!-- The picked mode's own note, on its own line (Phil, 2026-11-27). -->
            {#each picked as n (n.param)}<span class="picked">{@render coded(`\`${n.value}\`: ${n.text}`)}</span>{/each}
            {#if samples && !info.audacity.startsWith('none')}<span class="from">In Audacity: {info.audacity}.</span>{/if}
          </MoreInfo>
        </section>
        {#if step.effect === 'pull'}
        <!-- A pull's strokes are the jam itself, drawn on the stage: they
             stay out of the Toolbox, as its settings do. -->
        <PullSection {step} />
        {/if}
        <!-- How much of the jam shows, and where: always in sight. -->
        <BlendSection {step} />
        <!-- The rest of how it applies, folded away (Phil, 2026-12-06):
             encoding and channels, then placement. A collage, a text and a shape have
             neither: they are put where they are. -->
        {#if step.effect !== 'collage' && step.effect !== 'text' && step.effect !== 'shape'}
        <Toolbox open={!!app.toolboxOpen[step.uid]} ontoggle={() => app.toggleToolbox(step.uid)} set={toolboxSet} holds="encoding, channels, layout, bands &amp; seed">
        {#if samples}
        <div class="sample">
          <label>
            <span>Encoding</span>
            <select value={stepEncoding} onchange={(e) => app.setStepEncoding(step.uid, e.currentTarget.value || null)}>
              <option value="">Setlist ({app.recipe.encoding})</option>
              {#each encodings as enc (enc.id)}
                <option value={enc.id}>{enc.id}</option>
              {/each}
            </select>
          </label>
          <label>
            <span>Channels</span>
            <select
              value={stepChannels}
              onchange={(e) => {
                const v = e.currentTarget.value;
                app.setStepChannels(step.uid, v ? (Number(v) as Channels) : null);
              }}
            >
              <option value="">Setlist ({channelName(app.recipe.channels)})</option>
              {#each CHANNEL_CHOICES as [n, name] (n)}
                <option value={String(n)}>{name}</option>
              {/each}
            </select>
          </label>
          <!-- Tabs, as in the Source card, with Setlist first. -->
          <div class="layout">
            <span id="layout-{step.uid}">Pixel layout</span>
            <LayoutPicker value={stepLayout || null} inherit={app.recipe.layout ?? 'normal'} label="layout-{step.uid}" onchange={(l) => app.setStepLayout(step.uid, l)} />
          </div>
        </div>
        {:else if usesSamples(info)}
        <!-- Invert in a color mode (D-84): say why the pickers went away. -->
        <p class="dim pixels-note">Color modes work on whole pixels: Encoding doesn't apply.</p>
        {/if}
        {#if !drawn}
        <section class="group" aria-label="Placement">
          <h3 class="section-label">Placement</h3>
          <!-- Off: the step covers its whole region. On: it lands in seeded
               bands (hits), which the seed places. -->
          <label class="bands">
            <span>Bands</span>
            <span class="dim note">{banded ? 'scattered in seeded bands' : 'the whole picture'}</span>
            <input class="switch" type="checkbox" checked={banded} onchange={(e) => app.setBands(step.uid, e.currentTarget.checked)} />
          </label>
          {#each shownPlacement as spec (spec.name)}
            <ParamField uid={step.uid} {spec} value={step.params[spec.name]} />
          {/each}
          <!-- The seed decides where the hits land, so it lives here, with
               the dice that re-rolls it. Without bands it only matters to
               effects that draw inside their window (shuffle). -->
          {#if seeded}<div class="seed">
            <label for="seed-{step.uid}">Seed</label>
            <input
              id="seed-{step.uid}"
              type="text"
              inputmode="numeric"
              bind:value={seedText}
              onchange={() => app.setSeed(step.uid, seedText)}
              spellcheck="false"
              autocomplete="off"
            />
            <button
              class="icon"
              onclick={() => app.reroll(step.uid)}
              disabled={!seeded}
              title={seeded
                ? 'New seed: the same settings, landing somewhere else'
                : 'Nothing random here: with hits=0 the jam covers its whole region. Set hits above 0 to scatter it.'}
              aria-label="Re-roll seed"
            >
              <Dices size={18} strokeWidth={1.75} />
            </button>
          </div>{/if}
        </section>
        {/if}
        </Toolbox>
        {/if}
      {:else}
        <p class="err">Unknown effect `{step.effect}`.</p>
      {/if}

      <!-- What to do with the step itself, apart from its settings: keys
           with icons only; hold one for its name. -->
      <div class="foot" role="group" aria-label="Jam" {@attach glowing}>
        <button class="raised" {@attach tip} onclick={() => app.moveStep(step.uid, -1)} disabled={!app.canMoveStep(step.uid, -1)} title="Move up" aria-label="Move up">
          <ChevronUp size={20} strokeWidth={1.75} />
        </button>
        <button class="raised" {@attach tip} onclick={() => app.moveStep(step.uid, 1)} disabled={!app.canMoveStep(step.uid, 1)} title="Move down" aria-label="Move down">
          <ChevronDown size={20} strokeWidth={1.75} />
        </button>
        <button class="raised" {@attach tip} onclick={() => app.duplicateStep(step.uid)} title="Duplicate (with a new seed)" aria-label="Duplicate">
          <Copy size={18} strokeWidth={1.75} />
        </button>
        <!-- Its icon is a lamp: three flashes when pressed. Down here, not on
             the header, where scrolling bumps it, and away from Remove. -->
        {#if info && own.length && shakes(info) && !drawn}
          <button class={['raised shake', { flash: shaken }]} {@attach tip} onclick={shake} title="Shake: random settings for this jam (placement stays)" aria-label="Shake settings">
            {#key shaken}<Shuffle size={18} strokeWidth={1.75} />{/key}
          </button>
        {/if}
        <span class="grow"></span>
        <button class="raised danger" {@attach tip} onclick={remove} title="Remove this jam" aria-label="Remove jam">
          <Trash2 size={18} strokeWidth={1.75} />
        </button>
      </div>
    </div>
  {/if}
</article>

<style>
  /* In place of the first section, so it brings the same hairline. */
  .pixels-note {
    margin: 0;
    padding: 10px 4px;
    border-top: var(--hairline);
    font-size: 0.8rem;
  }

  .num {
    font-family: var(--font);
    font-variant-numeric: lining-nums tabular-nums;
    font-size: 0.9em;
  }

  /* A grouped card, as in iOS Settings. */
  article {
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
    overflow: hidden;
    transition:
      opacity 0.2s,
      transform 0.15s;
  }

  article.off {
    opacity: 0.5;
  }

  header {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 6px 6px 12px;
  }

  .n {
    min-width: 1.6em;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--fg-dim);
    font-variant-numeric: tabular-nums;
  }

  /* The name folds the card, and so does the rest of the header: its
     ::after stretches over the header, under the mask switch and the
     on/off switch (a "stretched link"; a button cannot hold buttons). */
  header {
    position: relative;
  }

  .name {
    flex: 0 1 auto;
    min-width: 0;
    justify-content: flex-start;
    gap: 8px;
    background: none;
    padding: 4px 2px;
    font-size: 1.05rem;
  }

  .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .effect {
    flex: none;
    font-size: 0.8rem;
    color: var(--fg-dim);
    font-variant-numeric: lining-nums tabular-nums;
  }

  .name:hover:not(:disabled) {
    background: none;
  }

  .name::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  header :global(.mask-toggle),
  .toggle {
    position: relative;
    z-index: 1;
  }

  .grow {
    flex: 1;
  }

  .glyph {
    display: inline-flex;
    color: var(--accent);
  }

  /* An encoding override, as a small tag. */
  .enc {
    font-size: 0.72rem;
    font-weight: 500;
    color: var(--fg-dim);
    background: var(--fill);
    padding: 1px 6px;
    border-radius: 5px;
  }


  .toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 6px;
    min-height: 36px;
    cursor: pointer;
  }

  .hk {
    display: grid;
    place-items: center;
    width: 44px;
    height: 26px;
    min-width: 0;
    min-height: 0;
    padding: 0;
  }

  /* On, then nearly out, as an LED blinks. */
  @keyframes flash {
    0%,
    50% {
      color: var(--accent);
      filter: drop-shadow(0 0 3px var(--accent)) drop-shadow(0 0 7px var(--accent));
    }
    60%,
    100% {
      color: color-mix(in srgb, var(--accent) 25%, transparent);
      filter: none;
    }
  }

  .led {
    width: 20px;
    height: 4px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--fg) 24%, transparent);
    transition:
      background 0.1s,
      box-shadow 0.1s;
  }

  .lit .led {
    background: var(--accent);
    box-shadow: 0 0 6px 1px var(--accent);
  }

  .body {
    padding: 0 14px 4px;
    display: flex;
    flex-direction: column;
  }

  /* Sections inside the card, divided by hairlines. */
  .group,
  .sample,
  .foot {
    border-top: var(--hairline);
    padding: 12px 0;
  }

  .group {
    display: flex;
    flex-direction: column;
    --row-gap: 12px;
    gap: var(--row-gap);
  }

  /* Encoding, channels and pixel layout: a row that wraps on a phone. */
  .sample {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .sample label {
    flex: 1 1 120px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  /* The pixel layout takes a line of its own under the two pickers. */
  .layout {
    flex: 1 1 100%;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .sample span,
  .seed label {
    font-size: 0.85rem;
    font-weight: 500;
  }

  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 0;
  }

  .foot .raised {
    display: grid;
    place-items: center;
    width: 44px;
    height: 36px;
    min-width: 0;
    min-height: 0;
    padding: 0;
  }

  /* One faint green for all of them at rest, lit while pressed. */
  .foot .raised {
    --lamp: var(--accent);
  }

  .foot .raised > :global(svg) {
    color: color-mix(in srgb, var(--accent) 62%, transparent);
  }

  .foot .raised:active:not(:disabled) > :global(svg) {
    color: var(--lamp);
    filter: drop-shadow(0 0 3px currentColor) drop-shadow(0 0 7px currentColor);
  }

  /* Remove stays red, as it is everywhere. */
  .foot .danger {
    --lamp: var(--danger);
  }

  .foot .danger > :global(svg) {
    color: var(--lamp);
  }

  .foot .flash > :global(svg) {
    animation: flash 0.25s 3;
  }

  .foot .grow {
    flex: 1;
  }

  /* Holding the header is a gesture (Edit mode): no text selection or
     system menu, and the card sinks a little while held, as on iOS. */
  header {
    -webkit-user-select: none;
    user-select: none;
    -webkit-touch-callout: none;
  }

  article:has(> header:global(.pressing)) {
    transform: scale(0.98);
    transition:
      opacity 0.2s,
      transform 0.45s ease-in;
  }

  .bands {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.9rem;
    font-weight: 500;
  }

  .bands .note {
    flex: 1;
    min-width: 0;
    font-size: 0.75rem;
    font-weight: 400;
  }

  .seed {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .seed input {
    flex: 1;
    min-width: 0;
    width: 100%;
  }

  .err {
    color: var(--danger);
    margin: 0;
    padding: 12px 0;
  }

  @media (pointer: coarse) {
    .toggle {
      min-height: var(--touch);
    }
  }
</style>
