<script lang="ts">
  // Smush, confirmed (0.10.0): the jams through the chosen one become one
  // picture, and only the jams below re-render. Keep the jams (on unless
  // the smush sits on a one-way one) keeps them in the project, so
  // Unsmush works after reopening it; off, the project keeps only the
  // picture, and the pictures and sounds only those jams used leave with
  // them. Undo brings a smush back either way while the page is open.
  import { app } from '../lib/app.svelte';

  let dialog: HTMLDialogElement;
  let keep = $state(true);

  $effect(() => {
    if (app.smushAsk && !dialog.open) {
      keep = app.smushCanKeep;
      dialog.showModal();
    } else if (!app.smushAsk && dialog.open) {
      dialog.close();
    }
  });

  const through = $derived(app.smushAsk?.through ?? 0);
  const steps = $derived(app.recipe.steps.slice(0, through));
  const first = $derived(steps[0] ? app.stepName(steps[0]) : '');
  const last = $derived(steps.length ? app.stepName(steps[steps.length - 1]) : '');
  const assets = $derived(through ? app.smushAssets(through) : { names: [], bytes: 0 });
  const earlier = $derived(app.recipe.smush);

  /** Bytes as people read them. */
  function size(b: number): string {
    return b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`;
  }
  const what = $derived(assets.names.length ? assets.names.join(', ') : '');

  function cancel() {
    if (app.smushing) return;
    app.smushAsk = null;
  }
</script>

<!-- Escape cancels; nothing changes. -->
<dialog
  bind:this={dialog}
  aria-labelledby="smush-title"
  oncancel={(e) => {
    e.preventDefault();
    cancel();
  }}
>
  <div class="body">
    <h2 id="smush-title">Smush {through === 1 ? '1 jam' : `${through} jams`}?</h2>
    <p>
      {#if through === 1}<span class="serif">{first}</span>{:else}<span class="serif">{first}</span> to <span class="serif">{last}</span>{/if}
      {earlier ? 'join the smushed picture' : through === 1 ? 'becomes one picture' : 'become one picture'}. The jams
      below keep working on top, and only they re-render.
    </p>
    <label class="row" class:disabled={!app.smushCanKeep}>
      <span class="lbl">
        <span>Keep the jams</span>
        <span class="dim small">
          {#if !app.smushCanKeep}
            The smush before this one is one-way, so these can't come back either.
          {:else if keep}
            Only in .glrx, to unsmush later.{#if what}
              Keeps {what}{assets.bytes ? ` (${size(assets.bytes)})` : ''}.{/if}
          {:else}
            One-way once saved: undo still brings them back until then.{#if what}
              {what} leave{assets.names.length === 1 ? 's' : ''} the project with them{assets.bytes ? ` (${size(assets.bytes)} less)` : ''}.{/if}
          {/if}
        </span>
      </span>
      <input class="switch" type="checkbox" bind:checked={keep} disabled={!app.smushCanKeep || app.smushing} />
    </label>
    <p class="dim small">While smushed, the crop and work size stay as they are.</p>
    <div class="buttons">
      <button onclick={cancel} disabled={app.smushing}>Cancel</button>
      <button class="primary" onclick={() => app.confirmSmush(keep && app.smushCanKeep)} disabled={app.smushing}>
        {app.smushing ? 'Smushing…' : 'Smush'}
      </button>
    </div>
  </div>
</dialog>

<style>
  /* As the New photo dialog. */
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
  }

  p {
    margin: 0;
  }

  .small {
    font-size: 0.82rem;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-top: var(--hairline);
    border-bottom: var(--hairline);
  }

  .row.disabled {
    opacity: 0.6;
  }

  .lbl {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .buttons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
</style>
