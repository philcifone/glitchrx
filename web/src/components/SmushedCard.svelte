<script lang="ts">
  // The smushed jams (0.10.0): one card at the top of the list, standing
  // for the picture they were pressed into. It says how many jams went in,
  // whether they are kept (and so can come back) and what the picture adds
  // to a project. Kept jams can be looked at, read only, and brought back
  // with Unsmush. Under the fold, Keep the jams says whether a saved
  // project carries them (the open page always does; the save dialog
  // has the same switch). In Edit mode it is a compact row that cannot be
  // selected or moved: it is always first.
  import FoldVertical from '@lucide/svelte/icons/fold-vertical';
  import UnfoldVertical from '@lucide/svelte/icons/unfold-vertical';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import { app } from '../lib/app.svelte';
  import { iconFor } from '../lib/icons';

  let { compact = false }: { compact?: boolean } = $props();

  const smush = $derived(app.recipe.smush);
  const kept = $derived(smush?.jams ?? []);
  const keep = $derived(smush?.keep !== false);
  const assets = $derived(kept.length ? app.keptAssets() : { ids: [], names: [], bytes: 0 });
  let open = $state(false);

  /** Bytes as people read them: 2.1 MB, 640 KB. */
  function size(b: number): string {
    return b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`;
  }

  const detail = $derived(
    smush
      ? [
          `${smush.count} ${smush.count === 1 ? 'jam' : 'jams'}`,
          kept.length ? (keep ? 'kept' : 'jams not saved') : 'one-way',
          smush.bytes ? size(smush.bytes) : '',
        ]
          .filter(Boolean)
          .join(' · ')
      : '',
  );
</script>

{#if smush}
  <section class="smushed" class:compact aria-label="Smushed jams">
    <div class="head">
      <span class="glyph"><FoldVertical size={18} strokeWidth={1.75} /></span>
      <span class="names">
        <span class="serif">Smushed</span>
        <span class="dim detail">{detail}</span>
      </span>
      <span class="grow"></span>
      {#if !compact && kept.length}
        <button class="plain unsmush" onclick={() => app.unsmush()} title="Bring the kept jams back on top">
          <UnfoldVertical size={16} strokeWidth={1.75} /> Unsmush
        </button>
        <button
          class="icon fold"
          class:open
          onclick={() => (open = !open)}
          aria-expanded={open}
          title={open ? 'Hide the kept jams' : 'Show the kept jams'}
          aria-label="Kept jams"
        >
          <ChevronDown size={18} strokeWidth={1.75} />
        </button>
      {/if}
    </div>
    {#if !compact && open && kept.length}
      <ol class="kept" aria-label="Kept jams">
        {#each kept as s, i (s.uid)}
          {@const Icon = iconFor(s.effect)}
          <li class:off={!s.enabled}>
            <span class="n">{i + 1}</span>
            <Icon size={15} strokeWidth={1.75} />
            <span class="serif">{s.name || s.effect}</span>
            {#if !s.enabled}<span class="dim">off</span>{/if}
          </li>
        {/each}
      </ol>
      <label class="keep">
        <span class="lbl">
          <span>Keep the jams in the project</span>
          <span class="dim small">
            {#if keep}
              Unsmush works after reopening the .glrx.{#if assets.names.length}
                Keeps {assets.names.join(', ')}{assets.bytes ? ` (${size(assets.bytes)})` : ''}.{/if}
            {:else}
              The .glrx gets the picture only{assets.names.length ? `, without ${assets.names.join(', ')}` : ''}. Until you
              close this page, Unsmush still works.
            {/if}
          </span>
        </span>
        <input class="switch" type="checkbox" checked={keep} onchange={(e) => app.setSmushKeep(e.currentTarget.checked)} />
      </label>
    {:else if !compact && !kept.length}
      <p class="dim note">One-way: the jams are gone, only their picture is here. Undo still brings them back.</p>
    {/if}
  </section>
{/if}

<style>
  /* A jam card's shape, with a pressed look: a hairline stack under it. */
  .smushed {
    background: var(--card);
    border-radius: var(--radius-lg);
    padding: 0 12px;
    box-shadow:
      0 3px 0 -1px var(--card),
      0 3px 0 0 var(--line, rgb(0 0 0 / 0.1)),
      0 6px 0 -2px var(--card),
      0 6px 0 -1px var(--line, rgb(0 0 0 / 0.1));
    margin-bottom: 6px;
  }

  .compact {
    margin-bottom: 14px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 48px;
  }

  .glyph {
    display: inline-flex;
    color: var(--accent);
  }

  .names {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .serif {
    font-size: 1.05rem;
  }

  .detail {
    font-size: 0.78rem;
  }

  .grow {
    flex: 1;
  }

  .unsmush {
    gap: 6px;
    font-size: 0.9rem;
  }

  .fold {
    color: var(--fg-dim);
    transition: transform 0.15s ease;
  }

  .fold.open {
    transform: rotate(180deg);
  }

  .kept {
    list-style: none;
    margin: 0;
    padding: 6px 0;
    border-top: var(--hairline);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .kept li {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--fg-dim);
  }

  .kept li .serif {
    color: var(--fg);
    font-size: 0.95rem;
  }

  .kept li.off {
    opacity: 0.6;
  }

  .n {
    width: 1.2em;
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
  }

  .keep {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0 10px;
    border-top: var(--hairline);
    cursor: pointer;
  }

  .keep .lbl {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 0.9rem;
  }

  .small {
    font-size: 0.78rem;
  }

  .note {
    margin: 0;
    padding: 0 0 10px;
    font-size: 0.78rem;
  }

  @media (prefers-reduced-motion: reduce) {
    .fold {
      transition: none;
    }
  }
</style>
