<script lang="ts">
  // A jam's blend, or a group's (0.10.0): opacity and the mask, as every app
  // of the family has them (rx-ui's MaskSection). A group's blends the
  // result of all its jams.
  //
  // MaskSection is a whole Toolbox. A group's holds nothing else, so there it
  // is used as it is. A jam's card has one Toolbox for this and its other
  // sections (encoding, placement), so there the inner one is always open and
  // its heading is hidden, with "Blend" in its place.
  import MaskSection from 'rx-ui/MaskSection.svelte';
  import { app } from '../lib/app.svelte';
  import type { JamGroup, StepState } from '../lib/types';

  let { step, group }: { step?: StepState; group?: JamGroup } = $props();

  const id = $derived(step?.uid ?? group?.id ?? '');
  const opacity = $derived(step ? app.opacity(step) : group ? app.groupOpacity(group) : 1);
</script>

{#snippet section()}
  <MaskSection
    host={app}
    {id}
    mask={step ? step.mask : group?.mask}
    {opacity}
    onopacity={(v) => (step ? app.setOpacity(id, v, false) : app.setGroupOpacity(id, v, false))}
    usable={(step ? step.enabled : !group?.off) && !!app.doc}
    open={!!step || !!app.toolboxOpen[id]}
    ontoggle={() => app.toggleToolbox(id)}
    tag={group ? 'group' : undefined}
    what={group ? 'group' : 'jam'}
  />
{/snippet}

{#if group}
  {@render section()}
{:else}
  <section class="blend" aria-label="Blend">
    <h3 class="section-label">Blend</h3>
    {@render section()}
  </section>
{/if}

<style>
  .blend {
    border-top: var(--hairline);
    padding-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .blend :global(.toolbox-head) {
    display: none;
  }

  .blend :global(.toolbox),
  .blend :global(.toolbox > .body) {
    border-top: none;
    padding-top: 0;
  }
</style>
