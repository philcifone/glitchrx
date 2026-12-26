<script lang="ts">
  // Presets: recipes saved on the server under a name, shared by every
  // device that uses it. Tap one to use it (undo brings the old recipe
  // back), or add its steps to the current recipe.
  import Save from '@lucide/svelte/icons/save';
  import ListPlus from '@lucide/svelte/icons/list-plus';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import XMark from 'rx-ui/XMark.svelte';
  import { app } from '../lib/app.svelte';

  let dialog: HTMLDialogElement;
  let name = $state('');

  export function show(): void {
    void app.loadPresets();
    dialog.showModal();
  }

  let saving = $state(false);

  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    try {
      if (await app.savePreset(name)) name = '';
    } finally {
      saving = false;
    }
  }

  function use(preset: string, append: boolean) {
    dialog.close();
    void app.applyPreset(preset, append);
  }

  function remove(preset: string) {
    if (confirm(`Delete the setlist "${preset}"? This cannot be undone.`)) void app.deletePreset(preset);
  }

  const canSave = $derived(name.trim() !== '' && app.recipe.steps.some((s) => s.enabled));
  // A preset's effects for its row: the first few, then "...".
  const summary = (effects: string[]) => {
    const shown = effects.slice(0, 4).join(', ');
    return effects.length > 4 ? `${shown}, ...` : shown;
  };
</script>

<dialog bind:this={dialog} aria-labelledby="presets-title">
  <div class="window-head lip closes">
    <h2 id="presets-title">Setlists</h2>
    <button class="icon-btn flat" onclick={() => dialog.close()} title="Close" aria-label="Close"><XMark /></button>
  </div>

  <div class="body scroll-well">
    <h3 class="section-label">Save this setlist</h3>
    <form class="group save" onsubmit={save}>
      <input
        type="text"
        bind:value={name}
        placeholder="Name"
        maxlength="60"
        autocomplete="off"
        spellcheck="false"
        aria-label="Setlist name"
      />
      <button class="button primary" class:busy={saving} type="submit" disabled={!canSave || saving} title="Save" aria-label="Save"><Save size={20} strokeWidth={1.75} />{#if saving}<i class="run"></i>{/if}</button>
    </form>
    <p class="dim small note">
      Jams, settings, seeds and masks, saved on this glitchrx server, so every device using it sees them.
    </p>

    <h3 class="section-label">Your setlists</h3>
    {#if app.presets.length === 0}
      <p class="dim small note">None yet. Build a setlist you like and save it above.</p>
    {:else}
      <ul class="listcard">
        {#each app.presets as p (p.name)}
          <li class="lrow">
            <button class="use open bare" onclick={() => use(p.name, false)} disabled={!!p.error || !app.doc} title={p.error ?? (!app.doc ? 'Open a photo first' : null) ?? `Use ${p.name} (replaces the jams; undo brings them back)`}>
              <span class="name">{p.name}</span>
              {#if p.error}
                <span class="small err">{p.error}</span>
              {:else}
                <span class="small dim">{p.steps} {p.steps === 1 ? 'jam' : 'jams'}: {summary(p.effects)}</span>
              {/if}
            </button>
            <button class="icon-btn flat" onclick={() => use(p.name, true)} disabled={!!p.error || !app.doc} title="Add its jams after the current ones" aria-label="Add the jams of {p.name}">
              <ListPlus size={18} strokeWidth={1.75} />
            </button>
            <button class="icon-btn flat danger" onclick={() => remove(p.name)} title="Delete" aria-label="Delete {p.name}">
              <Trash2 size={18} strokeWidth={1.75} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}

  </div>
</dialog>

<style>
  .body {
    padding: 8px var(--pad) var(--pad);
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    max-height: calc(100dvh - 120px);
  }

  .section-label {
    margin: 10px 4px 0;
  }

  .group {
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
  }

  .save {
    display: flex;
    gap: 8px;
    padding: 10px;
  }

  .save input {
    flex: 1;
    min-width: 0;
  }

  .note {
    margin: 0 4px;
  }

  .lrow {
    display: flex;
    align-items: center;
    padding-right: 6px;
  }

  .use {
    flex: 1;
    min-width: 0;
    min-height: 56px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    gap: 2px;
    padding: 8px 8px 8px 16px;
    text-align: left;
  }

  .use span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    font-size: 1rem;
  }

  .small {
    font-size: 0.82rem;
    font-weight: 400;
  }

  .err {
    color: var(--danger);
  }
</style>
