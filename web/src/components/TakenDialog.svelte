<!-- RX-UI: the name-taken question, a near copy of photoRx's. -->
<script lang="ts">
  // Saving onto a name that is taken (D-93): Replace, Keep both or Cancel.
  // Replace writes over the file (and the setlist beside it); Keep both
  // saves under the next free -1, -2, ...; Cancel saves nothing. Where the
  // server never allows Replace (the open photo's own file, a folder of
  // that name), only Keep both and Cancel are offered. Escape is Cancel.
  import { app } from '../lib/app.svelte';

  let dialog: HTMLDialogElement;
  /** Set once a button answers, so the close that follows does not cancel. */
  let answered = false;

  const ask = $derived(app.askTaken);

  $effect(() => {
    if (ask && !dialog.open) {
      answered = false;
      dialog.showModal();
    }
  });

  function answer(a: 'replace' | 'keep_both' | null) {
    answered = true;
    dialog.close();
    ask?.answer(a);
  }
</script>

<dialog bind:this={dialog} aria-labelledby="taken-title" onclose={() => !answered && ask?.answer(null)}>
  {#if ask}
    <div class="body">
      <h2 id="taken-title">{ask.file || 'That name'} already exists</h2>
      {#if !ask.replaceable}
        <p>It can't be replaced: it is the photo you have open, or not a file this can save over. Keep both saves under the next free name.</p>
      {:else if ask.project}
        <p>Replace it with these jams, or keep both under the next free name. The photo inside the project stays as it is.</p>
      {:else}
        <p>Replace it with this export, or keep both under the next free name.</p>
      {/if}
      <div class="buttons" class:three={ask.replaceable}>
        <button class="button" onclick={() => answer(null)}>Cancel</button>
        <button class="button" onclick={() => answer('keep_both')} class:primary={!ask.replaceable}>Keep both</button>
        {#if ask.replaceable}
          <button class="button primary" onclick={() => answer('replace')}>Replace</button>
        {/if}
      </div>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(380px, calc(100vw - 32px));
  }

  .body {
    padding: var(--pad);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  h2 {
    font-size: 1.25rem;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0;
  }

  .buttons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .buttons.three {
    grid-template-columns: 1fr 1fr 1fr;
  }
</style>
