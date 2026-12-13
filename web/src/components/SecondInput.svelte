<script lang="ts">
  // The vocoder's second input (0.10.0): a picture from the Pictures card
  // or a sound from the Sounds card. The switch shows one picker and the
  // settings that go with it (see BY_INPUT in lib/sounds.ts); the jam's
  // card does the hiding. A sound beats a picture, so switching to Picture
  // takes the sound off the jam (app.setSecondInput).
  import { app } from '../lib/app.svelte';

  let { uid }: { uid: string } = $props();

  const step = $derived(app.step(uid));
  const input = $derived(step ? app.inputOf(step) : 'picture');
  const OPTIONS = [
    { v: 'picture', label: 'Picture' },
    { v: 'sound', label: 'Sound' },
  ] as const;
</script>

<div class="field">
  <span class="name" id="{uid}-input">Second input</span>
  <div class="segmented choice" role="radiogroup" aria-labelledby="{uid}-input">
    {#each OPTIONS as o (o.v)}
      <button role="radio" aria-checked={input === o.v} class:on={input === o.v} onclick={() => app.setSecondInput(uid, o.v)}>
        {o.label}
      </button>
    {/each}
  </div>
</div>

<style>
  /* Laid out as ParamField's fields are. */
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .name {
    font-size: 0.9rem;
    font-weight: 500;
  }

  .choice {
    display: flex;
    width: 100%;
  }

  .choice button {
    flex: 1;
    min-width: 0;
    font-size: 0.85rem;
  }
</style>
