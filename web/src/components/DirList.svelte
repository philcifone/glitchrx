<!-- RX-UI: the folder list, copied in all three apps. -->
<script lang="ts">
  // The folders inside one folder, as a plain list like a file manager's:
  // `..` first (the folder above, when there is one), then each folder.
  // Used by the Open window and the folder picker.
  import FolderRow from './FolderRow.svelte';

  let {
    dirs,
    parent,
    ongo,
  }: {
    dirs: { name: string; path: string }[];
    /** The folder above, or null at the top. */
    parent: string | null;
    ongo: (path: string) => void;
  } = $props();
</script>

{#if parent !== null || dirs.length}
  <ul class="listcard">
    {#if parent !== null}
      <li>
        <FolderRow name=".." title="The folder above" label="The folder above" onopen={() => ongo(parent ?? '')} />
      </li>
    {/if}
    {#each dirs as d (d.path)}
      <li><FolderRow name={d.name} go onopen={() => ongo(d.path)} /></li>
    {/each}
  </ul>
{/if}
