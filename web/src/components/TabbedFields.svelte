<!-- RX-UI: a tool with tabs, the same in photoRx. -->
<script lang="ts">
  // Tabs that keep their own settings (0.11.0; the options round of
  // 2026-12-19, 1A 2A 3A 4B): Color balance's tones, Hue and saturation's
  // colors, and the channels of Curves and Levels. Each tab holds its own
  // values; switching tabs only changes which ones the controls show. A
  // dot marks a changed tab, as on Hue EQ's tabs in photoRx; a color
  // channel's tab is a light in its color instead, lit when changed.
  //
  // Hue and saturation's colors are a row of dots: All (a rainbow) first,
  // then the six colors. Several colors can be selected and are edited
  // together; a slider over different values reads "mixed" until moved.
  // Curves draws the other changed curves faintly behind the open one.
  //
  // Which tab is open is the card's own, not part of the recipe or its
  // history: a card opens on its first tab.
  import Check from '@lucide/svelte/icons/check';
  import ChannelLed from 'rx-ui/ChannelLed.svelte';
  import { app } from '../lib/app.svelte';
  import { tabChanged, tabHelp, tabLabel, tabParam } from '../lib/tabs';
  import type { EffectInfo, StepState } from '../lib/types';
  import CurveField from './CurveField.svelte';
  import LevelsField from './LevelsField.svelte';
  import ParamField from './ParamField.svelte';

  let { step, info }: { step: StepState; info: EffectInfo } = $props();

  const tabs = $derived(info.tabs!);
  /** The tabs chosen; none means the first. */
  let chosen = $state<string[]>([]);
  const open = $derived(chosen.length ? chosen : [tabs.names[0]]);
  const changed = (t: string) => tabChanged(info, tabs, t, step.params);

  /** A tab that is a color channel (Curves, Levels), for its light. */
  const channel = (t: string) => (t === 'rgb' || t === 'red' || t === 'green' || t === 'blue' ? t : null);

  /** Muted Gruvbox, one per color range (as the color dots had them). */
  const SWATCH: Record<string, string> = {
    reds: '#cc241d',
    yellows: '#d79921',
    greens: '#98971a',
    cyans: '#689d6a',
    blues: '#458588',
    magentas: '#b16286',
  };

  /**
   * A tap on a color: All alone, or the color added to or taken from the
   * colors selected (none left is All again). With one tab at a time, the
   * tab tapped.
   */
  function pick(t: string) {
    if (!tabs.multi || t === tabs.master) {
      chosen = [t];
      return;
    }
    const colors = open.filter((o) => o !== tabs.master);
    const next = colors.includes(t) ? colors.filter((o) => o !== t) : [...colors, t];
    // Keep the row's order, so the help line reads round the wheel.
    chosen = tabs.names.filter((n) => next.includes(n));
  }

  /** What the color row has selected, in words. */
  const editing = $derived.by(() => {
    if (open[0] === tabs.master) return 'Editing all colors';
    const names = open.map(tabLabel);
    if (names.length === 1) return `Editing ${names[0]}`;
    return `Editing ${names.slice(0, -1).join(', ')} and ${names[names.length - 1]} together`;
  });

  /** The single open tab, for the editors that show one (Curves, Levels). */
  const one = $derived(open[0]);
  const curveName = $derived(tabParam(tabs, one, 'points'));
  const curveSpec = $derived(info.params.find((p) => p.name === curveName));
  const curveText = $derived(step.params[curveName] ?? curveSpec?.default ?? '0:0/255:255');
  /** The other tabs' curves that change something, faint behind the open one. */
  const ghosts = $derived(
    tabs.names
      .filter((t) => t !== one && changed(t))
      .map((t) => ({ text: step.params[tabParam(tabs, t, 'points')] ?? '', channel: t })),
  );
</script>

<div class="tabbed">
  {#if tabs.multi}
    <div class="colors" role="tablist" aria-label="Colors" aria-multiselectable="true">
      {#each tabs.names as t (t)}
        {@const on = open.includes(t)}
        {@const all = t === tabs.master}
        <span class="slot">
          <button
            role="tab"
            class="dot"
            class:all
            aria-selected={on}
            onclick={() => pick(t)}
            title={all ? 'All colors' : tabLabel(t)}
            aria-label="{all ? 'All colors' : tabLabel(t)}{changed(t) ? ', changed' : ''}"
            style:--swatch={SWATCH[t]}
          >
            {#if on}<Check size={14} strokeWidth={2.5} />{/if}
          </button>
          {#if changed(t)}<span class="mark" aria-hidden="true"></span>{/if}
        </span>
      {/each}
    </div>
    <p class="what dim">{editing}</p>
  {:else}
    <div class="segmented" role="tablist" aria-label={info.id === 'balance' ? 'Tones' : 'Channel'}>
      {#each tabs.names as t (t)}
        {@const lamp = channel(t)}
        <button
          role="tab"
          aria-selected={one === t}
          aria-label="{tabLabel(t)}{changed(t) ? ', changed' : ''}"
          title={lamp ? tabLabel(t) : undefined}
          class:on={one === t}
          onclick={() => pick(t)}
        >
          {#if lamp}
            <ChannelLed channel={lamp} lit={changed(t)} />
          {:else}
            {tabLabel(t)}
            {#if changed(t)}<span class="mark" aria-hidden="true"></span>{/if}
          {/if}
        </button>
      {/each}
    </div>
  {/if}

  {#if info.id === 'curves'}
    {#key one}
      <CurveField
        uid={step.uid}
        text={curveText}
        channel={one}
        {ghosts}
        oninput={(v) => app.setParam(step.uid, curveName, v, false)}
        onchange={(v) => app.setParam(step.uid, curveName, v, true)}
      />
    {/key}
    <input
      class="num wide"
      type="text"
      value={curveText}
      onchange={(e) => {
        app.setParam(step.uid, curveName, e.currentTarget.value, true);
        e.currentTarget.value = curveText;
      }}
      spellcheck="false"
      autocomplete="off"
      aria-label="{tabLabel(one)} curve as text"
    />
  {:else if info.id === 'levels'}
    <LevelsField
      uid={step.uid}
      specs={info.params}
      params={step.params}
      prefix={one === tabs.master ? '' : `${one}_`}
      channel={one}
    />
  {:else}
    {#each tabs.params as p (p)}
      {@const names = open.map((t) => tabParam(tabs, t, p))}
      {@const spec = info.params.find((s) => s.name === names[0])}
      {#if spec}
        <ParamField
          uid={step.uid}
          {spec}
          value={step.params[spec.name]}
          label={p}
          help={tabHelp(spec, tabs, p)}
          targets={names}
          labels={open.map(tabLabel)}
        />
      {/if}
    {/each}
  {/if}
</div>

<style>
  .tabbed {
    display: flex;
    flex-direction: column;
    --row-gap: 10px;
    gap: var(--row-gap);
  }

  /* Four tabs share a phone's width: tighter than the usual segments. */
  .segmented button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 4px 4px;
    font-size: 0.85rem;
  }

  /* The changed mark: Hue EQ's dot. */
  .mark {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  /* The color row: each dot with room under it for the changed mark
     (11 px taller than a row of dots alone, option 3A). */
  .colors {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    flex-wrap: wrap;
  }

  .slot {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    min-height: 41px;
  }

  .dot {
    width: 30px;
    height: 30px;
    min-height: 30px;
    padding: 0;
    border-radius: 50%;
    border: none;
    background: var(--swatch);
    color: #fbf1c7;
    display: grid;
    place-items: center;
    /* Off: a quieter dot. On: full color with a ring. */
    opacity: 0.45;
    transition:
      opacity 0.12s,
      box-shadow 0.12s;
  }

  /* All: every color, round the wheel from red. */
  .dot.all {
    --swatch: #a89984;
    background: conic-gradient(#cc241d, #d79921, #98971a, #689d6a, #458588, #b16286, #cc241d);
  }

  .dot[aria-selected='true'] {
    opacity: 1;
    box-shadow:
      0 0 0 2px var(--card),
      0 0 0 4px var(--swatch);
  }

  /* A curve's text form, for exact or pasted values (as ParamField's). */
  .num.wide {
    width: 100%;
    font-size: 0.8rem;
    font-variant-numeric: tabular-nums;
  }

  .what {
    margin: -4px 0 0;
    font-size: 0.8rem;
  }

  @media (pointer: coarse) {
    .dot {
      width: 34px;
      height: 34px;
    }

    .slot {
      min-height: 45px;
    }
  }
</style>
