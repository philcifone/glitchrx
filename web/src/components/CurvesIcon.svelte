<!-- RX-UI: the curves icon, the same in photoRx. -->
<script lang="ts">
  // The curves adjustment's icon (Phil, 2026-11-28): Lucide's chart-spline
  // axes, with the classic tone-curve S of a photo editor in place of its
  // wandering line. Built on Lucide's own Icon, so it takes the same size,
  // stroke and color props as every other icon. Paths after Lucide's
  // chart-spline (ISC license).
  import { Icon, type IconNode, type LucideProps } from '@lucide/svelte';

  let props: LucideProps = $props();

  const NODE: IconNode = [
    ['path', { d: 'M3 3v16a2 2 0 0 0 2 2h16' }],
    // Shadows pulled down, highlights lifted: flat at both ends, steep
    // through the middle.
    ['path', { d: 'M7 17c4 0 5.5-1.5 6.5-6s2.5-6 6.5-6' }],
  ];
</script>

<Icon {...props} iconNode={NODE} />
