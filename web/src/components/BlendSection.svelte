<script lang="ts">
  // A jam's blend, or a group's (0.10.0): opacity and the mask, a section of
  // the card as every app of the family has it (rx-ui's MaskSection). A
  // group's blends the result of all its jams. A collage is given no mask:
  // what is cut, and what lies on top, do its work.
  import MaskSection from 'rx-ui/MaskSection.svelte';
  import { app } from '../lib/app.svelte';
  import type { JamGroup, StepState } from '../lib/types';

  let { step, group }: { step?: StepState; group?: JamGroup } = $props();

  const id = $derived(step?.uid ?? group?.id ?? '');
  const opacity = $derived(step ? app.opacity(step) : group ? app.groupOpacity(group) : 1);
</script>

<MaskSection
  host={app}
  {id}
  mask={step ? step.mask : group?.mask}
  {opacity}
  onopacity={(v) => (step ? app.setOpacity(id, v, false) : app.setGroupOpacity(id, v, false))}
  usable={(step ? step.enabled : !group?.off) && !!app.doc}
  what={group ? 'group' : 'jam'}
  maskable={step?.effect !== 'collage'}
/>
