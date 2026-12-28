<!-- RX-UI: a group in the list, over rx-ui's GroupPanel, a near copy of photoRx's. -->
<script lang="ts">
  // A group of the user's own (0.10.0): the family's group panel (rx-ui)
  // around its jams' cards, with the opacity and mask a jam has,
  // which here say how the group blends as one over the picture it gets.
  import GroupPanel from 'rx-ui/GroupPanel.svelte';
  import { liftInto } from 'rx-ui/dragrows';
  import { app } from '../lib/app.svelte';
  import { numbered } from '../lib/groups';
  import type { JamGroup, StepState } from '../lib/types';
  import { JAM } from '../lib/words';
  import StepCard from './StepCard.svelte';
  import BlendSection from './BlendSection.svelte';
  import MaskToggle from 'rx-ui/MaskToggle.svelte';

  let { group, steps }: { group: JamGroup; steps: { step: StepState; i: number }[] } = $props();

  const named = $derived(numbered(group.name));
</script>

<GroupPanel
  noun={JAM}
  name={named[0]}
  num={named[1]}
  size={steps.length}
  open={!app.collapsed[group.id]}
  onfold={() => app.toggleCollapsed(group.id)}
  off={!!group.off}
  onswitch={() => app.toggleGroupOff(group.id)}
  opacity={app.groupOpacity(group)}
  onungroup={() => app.ungroup(group.id)}
  lift={liftInto({ kind: 'group', id: group.id }, () => app.startEditingSteps(), '.toggle, .mask-toggle')}
>
  {#snippet badge()}
    <!-- The badge is the group mask's switch, as on a jam's header. -->
    {#if group.mask}
      <MaskToggle off={!!group.mask.off} what="this group's mask" onclick={() => app.toggleMaskOff(group.id)} />
    {/if}
  {/snippet}
  {#each steps as s (s.step.uid)}
    <li data-uid={s.step.uid}><StepCard step={s.step} index={s.i} /></li>
  {/each}
  {#snippet blend()}<BlendSection {group} />{/snippet}
</GroupPanel>
