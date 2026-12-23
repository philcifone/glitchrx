<script lang="ts">
  // The Source card (0.10.1): the setlist's settings for how the photo
  // becomes sound, in one card at the top of the jam panel. It replaces
  // the Encoding and Canvas cards, which sat side by side at uneven
  // heights. A row of tabs (Crop, Work size, Layout, Encoding, Channels),
  // each showing its value; a tap opens that tab's controls under the row,
  // a second tap closes them. Under them, Libraries: the setlist's
  // pictures and sounds, and the zoom. With no photo open, only the tabs
  // that apply without one: Layout, Encoding and Channels.
  //
  // Nothing in the card wraps, however narrow the panel (a 320 px desktop
  // panel, or a phone with the add tab out): the card is a size container,
  // and its gaps, padding and type are clamp()s of its width in `cqi`
  // (1% of the container's width), so they shrink together. A label that
  // still cannot fit ends in an ellipsis.
  import CropIcon from '@lucide/svelte/icons/crop';
  import ZoomIn from '@lucide/svelte/icons/zoom-in';
  import ZoomOut from '@lucide/svelte/icons/zoom-out';
  import Images from '@lucide/svelte/icons/images';
  import AudioLines from '@lucide/svelte/icons/audio-lines';
  import { app } from '../lib/app.svelte';
  import { WORK_SIZES } from '../lib/canvas';
  import { CHANNEL_CHOICES, channelName } from '../lib/channels';
  import { encodingFamilies, switchFamily } from '../lib/encoding';
  import { LAYOUT_CHOICES, layoutLabel, parseLayout } from '../lib/layout';
  import { percent } from '../lib/view';
  import LayoutPicker from './LayoutPicker.svelte';
  import MoreInfo from './MoreInfo.svelte';

  type Tab = 'crop' | 'size' | 'layout' | 'encoding' | 'channels';

  /** The open tab, if any: closed to begin with, the card at its shortest. */
  let open = $state<Tab | null>(null);

  const g = $derived(app.geometry);
  /** Crop has the stage while it is open; the rest waits for Done. */
  const busy = $derived(!!app.cropping);
  /** A smush (0.10.0) is a picture of this canvas: it stays as it is. */
  const smushed = $derived(!!app.recipe.smush);

  // Encoding: the server's list, grouped by sample size.
  const encodings = $derived(app.config?.encodings ?? []);
  const current = $derived(encodings.find((e) => e.id === app.recipe.encoding));
  const families = $derived(encodingFamilies(encodings.map((e) => e.id)));
  const family = $derived(families.find((f) => f.members.some((m) => m.id === app.recipe.encoding)));
  /** Encoding descriptions come from the server in lower case. */
  const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

  /** Where each encoding comes from in audio, for its More info (D-83). */
  const ORIGIN: Record<string, string> = {
    u8: 'In audio: 8-bit WAV files and early PC sound cards.',
    s8: 'In audio: Amiga samples and the trackers that played them.',
    s16le: 'In audio: CD quality, and most WAV files.',
    s16be: 'In audio: AIFF files; the same as s16le with the two bytes swapped.',
    s24le: 'In audio: studio recording depth, in WAV files.',
    s24be: 'In audio: studio recording depth, in AIFF files.',
    ulaw: 'In audio: telephone lines in North America and Japan (G.711), which give quiet sounds more of the 8 bits.',
    alaw: 'In audio: telephone lines in Europe and most of the world (G.711), a close cousin of ulaw.',
  };

  const workSize = $derived(app.recipe.work_size ?? null);
  const layout = $derived(parseLayout(app.recipe.layout));

  /** The tabs, each with its value as the tab shows it and in full. */
  const tabs = $derived.by(() => {
    const all: { id: Tab; label: string; value: string; title: string; mono?: boolean; doc?: boolean }[] = [
      {
        id: 'crop',
        label: 'Crop',
        value: app.recipe.crop ? 'On' : 'Off',
        title: app.recipe.crop ? 'Crop: the photo is cropped' : 'Crop: the whole photo',
        doc: true,
      },
      {
        id: 'size',
        label: 'Work size',
        value: WORK_SIZES.find((w) => w.size === workSize)?.label ?? `${workSize}`,
        title: 'Work size: the size the jams run on',
        doc: true,
      },
      {
        id: 'layout',
        label: 'Layout',
        // Short on the tab ("BMP 8-bit"), in full in its tooltip.
        value: `${LAYOUT_CHOICES.find(([b]) => b === layout.base)?.[1] ?? 'Normal'}${layout.palette ? ' 8-bit' : ''}`,
        title: `Pixel layout: ${layoutLabel(app.recipe.layout)}`,
      },
      {
        id: 'encoding',
        label: 'Encoding',
        value: app.recipe.encoding,
        title: `Encoding: ${app.recipe.encoding}${current ? `, ${current.describe}` : ''}`,
        mono: true,
      },
      {
        id: 'channels',
        label: 'Channels',
        value: channelName(app.recipe.channels),
        title: 'Channels: how the samples are split',
      },
    ];
    return all.filter((t) => !t.doc || !!app.doc);
  });

  /** The open tab, if it is still shown (a photo closed hides Crop). */
  const shown = $derived(tabs.some((t) => t.id === open) ? open : null);

  function toggle(t: Tab): void {
    open = open === t ? null : t;
  }
</script>

<div class="source">
  <h3 class="section-label">Source</h3>
  <section class="card" aria-label="Source">
    <div class="tabs">
      {#each tabs as t (t.id)}
        <button
          class="part raised"
          class:hk={t.id === 'crop'}
          class:on={shown === t.id}
          class:lit={t.id === 'crop' && !!app.recipe.crop}
          aria-label={t.id === 'crop' ? t.title : undefined}
          aria-expanded={shown === t.id}
          aria-controls="source-drawer"
          onclick={() => toggle(t.id)}
          title={t.title}
        >
          {#if t.id === 'crop'}
            <!-- A hardware key (~/.claude/patterns/keys.md, as ScanRx's): the
                 icon alone, and an LED lit while the photo is cropped. -->
            <i class="led"></i>
            <CropIcon size={22} strokeWidth={1.75} />
          {:else}
            <span class="k">{t.label}</span>
            <span class="v" class:mono={t.mono}>{t.value}</span>
          {/if}
        </button>
      {/each}
    </div>

    {#if shown}
      <div class="drawer" id="source-drawer">
        {#if shown === 'crop'}
          <span class="name">Crop: keep part of the photo, or of the result</span>
          <div class="line">
            <button class="pill raised" class:on={!!app.recipe.crop} onclick={() => app.startCrop()} disabled={busy || smushed}>
              <CropIcon size={18} strokeWidth={1.75} /> Edit crop
            </button>
            <button class="pill raised" onclick={() => app.clearCrop()} disabled={busy || smushed || !app.recipe.crop}>Clear</button>
          </div>
          {#if smushed}<p class="dim fixed">Smushed: the crop stays as it is until you unsmush.</p>{/if}
        {:else if shown === 'size'}
          <span class="name">Work size: the size the jams run on</span>
          <div class="segmented" role="radiogroup" aria-label="Work size">
            {#each WORK_SIZES as ws (ws.label)}
              <button
                role="radio"
                aria-checked={workSize === ws.size}
                class:on={workSize === ws.size}
                onclick={() => app.setWorkSize(ws.size)}
                disabled={busy || smushed || (ws.size !== null && !!app.croppedSize && Math.max(app.croppedSize.w, app.croppedSize.h) <= ws.size)}
              >
                {ws.label}
              </button>
            {/each}
          </div>
          {#if smushed}<p class="dim fixed">Smushed: the work size stays as it is until you unsmush.</p>{/if}
          <MoreInfo>
            The work size is the size the jams run on. Smaller sizes render faster and coarsen the glitch; Full gives the
            finest texture. Compare a few before exporting.
          </MoreInfo>
        {:else if shown === 'layout'}
          <span class="name" id="layout-label">Pixel layout: the order the jams read the bytes in</span>
          <LayoutPicker value={app.recipe.layout ?? 'normal'} label="layout-label" onchange={(l) => app.setLayout(l ?? 'normal')} />
          <MoreInfo>
            The pixel layout is the order the jams read the bytes in, as another file format holds them. Normal is top-down
            rows of red, green and blue. BMP is a Windows bitmap's order: rows bottom-up, so what moves forward moves up the
            picture; blue, green, red; and each row padded to a multiple of 4 bytes, which shifts the colors from row to row
            when the width calls for it. With 8-bit, the picture is first cut to 256 colors and each pixel is the number of
            its color, so bending jumps between colors, and the whole picture comes back in those 256. Planar is all the
            red, then all the green, then all the blue. Masks and opacity still apply in the picture's own places. Any jam
            can override it.
          </MoreInfo>
        {:else if shown === 'encoding'}
          <span class="name">Encoding: which bytes make one sample</span>
          <!-- In two steps: the sample size, then its one choice. -->
          <div class="segmented" role="radiogroup" aria-label="Sample size">
            {#each families as f (f.id)}
              <button
                role="radio"
                aria-checked={family?.id === f.id}
                class:on={family?.id === f.id}
                onclick={() => app.setEncoding(switchFamily(app.recipe.encoding, f, families))}
              >
                {f.label}
              </button>
            {/each}
          </div>
          {#if family}
            <div class="segmented" role="radiogroup" aria-label={family.choice}>
              {#each family.members as m (m.id)}
                <button
                  role="radio"
                  aria-checked={app.recipe.encoding === m.id}
                  class:on={app.recipe.encoding === m.id}
                  onclick={() => app.setEncoding(m.id)}
                  title={m.id}
                >
                  {m.label}
                </button>
              {/each}
            </div>
          {/if}
          {#if current}
            <p class="dim cap"><code>{current.id}</code> · {ORIGIN[current.id] ?? cap(current.describe)}</p>
            <MoreInfo>
              {cap(current.describe)}. The encoding decides which bytes make one audio sample and where its silence sits, so
              the same jam looks different in each. Any jam can override it.
            </MoreInfo>
          {/if}
        {:else if shown === 'channels'}
          <span class="name">Channels: how the samples are split</span>
          <div class="segmented" role="radiogroup" aria-label="Channels">
            {#each CHANNEL_CHOICES as [n, name, title] (n)}
              <button
                role="radio"
                aria-checked={app.recipe.channels === n}
                class:on={app.recipe.channels === n}
                onclick={() => app.setChannels(n)}
                {title}
              >
                {name}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if app.doc}
      <div class="libraries">
        <span class="name">Libraries</span>
        <div class="line">
          <!-- The Pictures card (0.10.0) opens out of this button, under the
               card; the count is how many pictures the setlist holds. -->
          <button
            class="pill raised"
            id="pictures-button"
            class:on={app.picturesOpen}
            onclick={() => app.togglePictures()}
            aria-expanded={app.picturesOpen}
            aria-controls="pictures-card"
            title="Pictures: the other pictures jams such as the vocoder use"
          >
            <Images size={18} strokeWidth={1.75} />
            <span class="label">Pictures</span>
            {#if app.pictures.length}
              {#key app.picturesPop}
                <span class="count" class:pop={app.picturesPop > 0}>{app.pictures.length}</span>
              {/key}
            {/if}
          </button>
          <!-- The Sounds card (0.10.0) opens the same way; the two take turns. -->
          <button
            class="pill raised"
            id="sounds-button"
            class:on={app.soundsOpen}
            onclick={() => app.toggleSounds()}
            aria-expanded={app.soundsOpen}
            aria-controls="sounds-card"
            title="Sounds: songs and recordings jams such as the vocoder can use in place of a picture"
          >
            <AudioLines size={18} strokeWidth={1.75} />
            <span class="label">Sounds</span>
            {#if app.sounds.length}
              {#key app.soundsPop}
                <span class="count" class:pop={app.soundsPop > 0}>{app.sounds.length}</span>
              {/key}
            {/if}
          </button>
          <button
            class="zoom raised"
            class:on={app.zoomed}
            onclick={() => app.toggleZoom()}
            disabled={busy || !g}
            title={app.zoomed
              ? 'Back to fit (Z, or double tap)'
              : 'Zoom to 100% (Z, or double tap; pinch to zoom). Press and hold the photo for the original.'}
            aria-label={app.zoomed ? 'Zoom to fit' : 'Zoom to 100%'}
          >
            {#if app.zoomed && g}
              <ZoomOut size={18} strokeWidth={1.75} />
              <span class="label">{percent(app.view, g)}%</span>
            {:else}
              <ZoomIn size={18} strokeWidth={1.75} />
            {/if}
          </button>
        </div>
      </div>
    {/if}
  </section>
</div>

<style>
  /* The size container: every clamp() below reads its width. */
  .source {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .source > .section-label {
    margin: 0 4px;
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: var(--radius-lg);
    padding: clamp(7px, 2.6cqi, 10px);
  }

  /* The tabs: five equal keys, the label small over the value. The gap
     leaves each key's side its room. */
  .tabs {
    display: flex;
    gap: clamp(6px, 2.2cqi, 8px);
  }

  .part {
    flex: 1 1 0;
    min-width: 0;
    min-height: 52px;
    flex-direction: column;
    gap: 1px;
    padding: 0 clamp(1px, 0.8cqi, 4px);
  }

  .part .k,
  .part .v {
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .part .k {
    font-size: clamp(8.5px, 2.75cqi, 10.5px);
    font-weight: 400;
    color: var(--fg-dim);
  }

  .part .v {
    font-size: clamp(9.5px, 3.5cqi, 13px);
  }

  .part .v.mono {
    font-family: var(--font-mono);
    font-weight: 400;
    font-size: clamp(10.5px, 3.9cqi, 14.5px);
  }

  .part.on .k,
  .part.on .v {
    color: var(--accent);
  }

  /* Crop: its icon, green, under the LED bar. Open, the key is tinted as
     any key that is on; only a crop lights the LED. */
  .part.hk {
    padding-top: 9px;
  }

  .part.hk :global(svg) {
    color: var(--accent);
  }

  .part.hk.on {
    --face: color-mix(in srgb, var(--accent) 16%, var(--key));
  }

  .led {
    position: absolute;
    top: 6px;
    left: 50%;
    width: 14px;
    height: 3px;
    margin-left: -7px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--fg) 24%, transparent);
    transition:
      background 0.1s,
      box-shadow 0.1s;
  }

  .lit .led {
    background: var(--accent);
    box-shadow: 0 0 6px 1px var(--accent);
  }

  /* The open tab's controls, and the libraries, each under a hairline. */
  .drawer,
  .libraries {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 10px;
    border-top: var(--hairline);
  }

  .name {
    margin: 0 2px;
    font-size: clamp(11px, 3.2cqi, 12px);
    color: var(--fg-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Segmented controls here and in the layout picker: equal cells whose
     padding and type shrink before anything wraps. */
  .drawer :global(.segmented) {
    display: flex;
  }

  .drawer :global(.segmented button) {
    flex: 1 1 0;
    min-width: 0;
    padding: 4px clamp(1px, 0.8cqi, 4px);
    font-size: clamp(11px, 3.4cqi, 13px);
    white-space: nowrap;
  }

  .drawer :global(.bmp) {
    gap: clamp(6px, 2.2cqi, 8px);
  }

  .drawer :global(.chip) {
    padding: 4px clamp(2px, 1cqi, 8px);
    font-size: clamp(11px, 3.3cqi, 12.5px);
  }

  .cap {
    margin: 0 2px;
    font-size: 0.78rem;
  }

  .fixed {
    margin: 0 2px;
    font-size: 0.78rem;
  }

  .line {
    display: flex;
    align-items: center;
    gap: clamp(6px, 2.2cqi, 8px);
  }

  /* Keys: Edit crop and Clear, Pictures and Sounds. */
  .pill {
    position: relative;
    flex: 1 1 0;
    min-width: 0;
    min-height: 36px;
    padding: 4px clamp(4px, 1.5cqi, 10px);
    gap: clamp(4px, 1.6cqi, 7px);
    font-size: clamp(11.5px, 3.4cqi, 13px);
    font-weight: 400;
    white-space: nowrap;
  }

  .pill .label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pill :global(svg),
  .zoom :global(svg) {
    flex: none;
    color: var(--accent);
  }

  .zoom {
    flex: none;
    min-width: clamp(36px, 11cqi, 44px);
    min-height: 36px;
    padding: 4px clamp(6px, 2cqi, 10px);
    font-size: clamp(11.5px, 3.4cqi, 13px);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  /* On: cropped, a library open, or zoomed in. */
  .pill.on,
  .zoom.on {
    color: var(--accent);
  }

  /* How many pictures or sounds the setlist holds. */
  .count {
    flex: none;
    min-width: 16px;
    height: 16px;
    border-radius: 8px;
    padding: 0 4px;
    background: var(--accent);
    color: var(--accent-fg);
    font-size: 10.5px;
    line-height: 16px;
    font-weight: 600;
    text-align: center;
  }

  /* One added while its card is folded: a small pop. */
  .count.pop {
    animation: pop 0.36s cubic-bezier(0.32, 0.72, 0, 1);
  }

  @keyframes pop {
    40% {
      transform: scale(1.35);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .count.pop {
      animation: none;
    }
  }
</style>
