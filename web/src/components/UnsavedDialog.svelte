<script lang="ts">
  // Opening another photo over unsaved work: Save (the Export window),
  // Don't save, or Cancel. Escape is Cancel. Laid out as TakenDialog.
  import { app } from '../lib/app.svelte';

  let dialog: HTMLDialogElement;
  /** Set once a button answers, so the close that follows does not cancel. */
  let answered = false;

  const ask = $derived(app.askUnsaved);

  $effect(() => {
    if (ask && !dialog.open) {
      answered = false;
      dialog.showModal();
    }
  });

  function answer(a: 'save' | 'discard' | null) {
    answered = true;
    dialog.close();
    ask?.answer(a);
  }
</script>

<dialog bind:this={dialog} aria-labelledby="unsaved-title" onclose={() => !answered && ask?.answer(null)}>
  {#if ask}
    <div class="body">
      <h2 id="unsaved-title">Save your work first?</h2>
      <p>What you made of {app.doc?.project ?? app.doc?.name ?? 'this photo'} isn't saved, and another photo starts fresh.</p>
      <div class="buttons three">
        <button class="button" onclick={() => answer(null)}>Cancel</button>
        <button class="button" onclick={() => answer('discard')}>Don't save</button>
        <button class="button primary" onclick={() => answer('save')}>Save</button>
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

  .buttons .button {
    white-space: nowrap;
    padding-inline: 8px;
  }

  .buttons.three {
    /* "Don't save" on one line, on a phone too. */
    grid-template-columns: 1fr 1.35fr 1fr;
  }
</style>
