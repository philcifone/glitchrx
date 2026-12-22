<script lang="ts">
  // A group of the user's own (0.10.0): its jams' cards on a tinted panel,
  // as a preset group's are, under a header with its name, a fold, and one
  // switch that leaves all of its jams out of the render (each keeps its
  // own switch underneath). Its Toolbox holds how the group blends as one
  // over the picture it gets: opacity and a mask, the same Blend section a
  // jam's Toolbox has. The panel and its Toolbox are tinted green, so the
  // group's Toolbox is not read as the last jam's (Phil, 2026-12-11, A2).
  // Ungroup keeps the jams and drops the group.
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { app } from '../lib/app.svelte';
  import { numbered } from '../lib/groups';
  import type { JamGroup, StepState } from '../lib/types';
  import StepCard from './StepCard.svelte';
  import Toolbox from './Toolbox.svelte';
  import BlendSection from './BlendSection.svelte';
  import MaskToggle from './MaskToggle.svelte';

  let { group, steps }: { group: JamGroup; steps: { step: StepState; i: number }[] } = $props();

  const open = $derived(!app.collapsed[group.id]);
  const opacity = $derived(app.groupOpacity(group));
  const named = $derived(numbered(group.name));
</script>

<li class="panel" class:off={group.off} aria-label="Group {group.name}">
  <div class="ghead">
    <button class="name" onclick={() => app.toggleCollapsed(group.id)} aria-expanded={open} title={open ? 'Fold the group' : 'Open the group'}>
      <span class="chev">{#if open}<ChevronDown size={16} strokeWidth={1.75} />{:else}<ChevronRight size={16} strokeWidth={1.75} />{/if}</span>
      <span class="serif label">{named[0]}{#if named[1]}<span class="num">{named[1]}</span>{/if}</span>
      <span class="count">{steps.length} jams</span>
    </button>
    <!-- The badge is the group mask's switch, as on a jam's header. -->
    {#if group.mask}
      <MaskToggle off={!!group.mask.off} what="this group's mask" onclick={() => app.toggleMaskOff(group.id)} />
    {/if}
    {#if opacity < 1}<span class="enc">{Math.round(opacity * 100)}%</span>{/if}
    <span class="grow"></span>
    <label class="toggle" title={group.off ? 'Turn this group on' : 'Turn this group off'}>
      <input class="switch" type="checkbox" checked={!group.off} onchange={() => app.toggleGroupOff(group.id)} />
      <span class="visually-hidden">Group enabled</span>
    </label>
  </div>
  {#if open}
    <ol class="inner">
      {#each steps as s (s.step.uid)}
        <li><StepCard step={s.step} index={s.i} /></li>
      {/each}
    </ol>
    <div class="tools">
      <Toolbox uid={group.id} set={opacity < 1 || !!group.mask} held={app.masking === group.id} tag="group" holds="opacity, masks">
        <BlendSection {group} />
      </Toolbox>
      <div class="gfoot">
        <span class="grow"></span>
        <button class="plain" onclick={() => app.ungroup(group.id)} title="Keep the jams, drop the group">Ungroup</button>
      </div>
    </div>
  {/if}
</li>

<style>
  /* As a preset group's panel (StepStack), tinted green: the group is
     one thing, and its Toolbox below says so in the same color. */
  .panel {
    background: color-mix(in srgb, var(--accent) 9%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 22%, transparent);
    border-radius: calc(var(--radius-lg) + 4px);
    padding: 4px 6px 2px;
    transition: opacity 0.2s;
  }

  .panel.off {
    opacity: 0.5;
  }

  .ghead {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 0 4px 2px;
    min-width: 0;
  }

  .panel:has(.inner) .ghead {
    margin-bottom: 8px;
    border-bottom: 1px solid color-mix(in srgb, var(--accent) 25%, transparent);
  }

  .name {
    flex: 0 1 auto;
    min-width: 0;
    justify-content: flex-start;
    gap: 6px;
    padding: 4px 2px;
    background: none;
    font-weight: 400;
  }

  .name:hover:not(:disabled) {
    background: none;
  }

  .chev {
    display: inline-flex;
    color: var(--fg-dim);
  }

  .label {
    font-size: 1.05rem;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .num {
    font-family: var(--font);
    font-variant-numeric: lining-nums tabular-nums;
    font-size: 0.9em;
  }

  .count {
    flex: none;
    font-size: 0.72rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-dim);
  }

  /* An opacity under 100%, as a jam's header shows its own. */
  .enc {
    font-size: 0.72rem;
    font-weight: 500;
    color: var(--fg-dim);
    background: var(--fill);
    padding: 1px 6px;
    border-radius: 5px;
  }

  .grow {
    flex: 1;
  }

  .toggle {
    display: inline-flex;
    align-items: center;
    padding: 0 6px;
    min-height: 36px;
    cursor: pointer;
  }

  .inner {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  /* The group's own Toolbox and foot, on a card below its jams: deeper
     green, with a green edge and heading, where a jam's Toolbox is grey. */
  .tools {
    margin-top: 8px;
    padding: 0 12px;
    --under: color-mix(in srgb, var(--accent) 13%, var(--card));
    background: var(--under);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--accent) 38%, transparent),
      var(--raised-low);
    border-radius: var(--radius-lg);
    --hairline: 1px solid color-mix(in srgb, var(--accent) 25%, transparent);
  }

  .tools :global(.toolbox) {
    border-top: none;
  }

  .tools :global(.toolbox .head) {
    color: var(--accent);
  }

  .gfoot {
    display: flex;
    align-items: center;
    border-top: var(--hairline);
    padding: 2px 0;
  }

  .gfoot .plain {
    font-size: 0.9rem;
  }

  @media (pointer: coarse) {
    .toggle {
      min-height: var(--touch);
    }
  }
</style>
