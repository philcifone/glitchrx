<!-- RX-UI: the bottom bar's file name, copied from photoRx. -->
<!-- A file's name on a bottom bar. Too long for its line, it gives way in
     its middle, so its ending always shows (lib/shortname.ts). -->
<script lang="ts">
  import { splitName } from '../lib/shortname';

  let { name, title = name }: { name: string; title?: string } = $props();
  const parts = $derived(splitName(name));
</script>

<span class="name" {title}><span class="head">{parts[0]}</span><span class="tail">{parts[1]}</span></span>

<style>
  .name {
    display: flex;
    min-width: 0;
    overflow: hidden;
    font-weight: 600;
    color: var(--fg);
    white-space: pre;
  }
  .head {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tail {
    flex: none;
  }
</style>
