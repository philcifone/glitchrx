<!-- RX-UI: the phone's pull-down name tab, a near copy of photoRx's. -->
<!-- The name tab at the top left is also a drawer's handle: it pulls a short
     menu down out of the top edge. It follows the finger, and let go it opens
     or closes the way it was going; a tap does the same. Only the arrow at
     its end takes taps and pulls: the name is a name. photoRx's also says
     which folder you are in, and has the way back on it. -->
<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import ListRestart from '@lucide/svelte/icons/list-restart';
  import Moon from '@lucide/svelte/icons/moon';
  import Settings from '@lucide/svelte/icons/settings';
  import Sun from '@lucide/svelte/icons/sun';
  import { Tween, prefersReducedMotion } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import HangingTab from './HangingTab.svelte';
  import { hangingCurve } from '../lib/edgetab';
  import { currentTheme, setTheme } from '../lib/theme';

  let {
    onopen = null,
    onpresets = null,
    onsettings,
    version = '',
    depth,
    safe,
    width = $bindable(0),
  }: {
    /** Open and Setlists; without them (while a mask is drawn) no lines. */
    onopen?: (() => void) | null;
    onpresets?: (() => void) | null;
    onsettings: () => void;
    /** The running server's, at the foot of the menu. */
    version?: string;
    /** Its depth below the status bar, and the status bar's height. */
    depth: number;
    safe: number;
    /** Out: how wide it is. */
    width?: number;
  } = $props();

  const CHEVRON = 20; // the arrow's room, px
  const CURVE = 26; // half the curve's run, which the words stay clear of
  let words = $state(0);
  $effect(() => {
    width = Math.max(114, words + CHEVRON + CURVE + 22);
  });

  // The theme can change in Settings too, so it is read as the drawer comes.
  let dark = $state(currentTheme() === 'dark');
  function chooseTheme() {
    setTheme(dark ? 'light' : 'dark');
    dark = !dark;
  }

  // How far it is pulled: 0 shut, 1 open. The part of the tab behind the
  // status bar goes as the drawer, which has that room itself, comes.
  const pulled = new Tween(0, { duration: 240, easing: cubicOut });
  let open = $state(false);
  let drawer = $state(0);
  const h = $derived(depth + safe * (1 - Math.min(1, pulled.current)));
  const curve = $derived(hangingCurve(h, Math.min(52, width - 24)));

  function settle(to: boolean) {
    dark = currentTheme() === 'dark';
    open = to;
    void pulled.set(to ? 1 : 0, prefersReducedMotion.current ? { duration: 0 } : undefined);
  }

  /** Pixels of drag from shut to open. */
  const run = $derived(Math.max(1, drawer - safe));
  let drag: { y: number; from: number; moved: boolean } | null = null;
  function down(e: PointerEvent) {
    if (e.button !== 0 || !(e.target as Element).closest('.handle')) return;
    dark = currentTheme() === 'dark';
    drag = { y: e.clientY, from: pulled.current, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const d = e.clientY - drag.y;
    if (Math.abs(d) > 6) drag.moved = true;
    if (!drag.moved) return;
    const p = Math.max(0, drag.from + d / run);
    // Past its end it gives a little, as iOS's do.
    void pulled.set(p > 1 ? 1 + (p - 1) * 0.12 : p, { duration: 0 });
  }
  function up(e: PointerEvent) {
    const was = drag;
    drag = null;
    if (!was) return;
    if (!was.moved) return settle(e.type === 'pointerup' ? !open : open);
    settle(was.from > 0.5 ? pulled.current > 0.75 : pulled.current > 0.25);
  }

  /** A line's work, with the drawer going back up. */
  function pick(then: () => void) {
    settle(false);
    then();
  }

  function keys(e: KeyboardEvent) {
    if (!open || e.key !== 'Escape') return;
    e.stopPropagation(); // not also what is under it
    settle(false);
  }
</script>

<svelte:window onkeydowncapture={keys} />

{#if open}<button class="behind" tabindex="-1" aria-label="Close the menu" onclick={() => settle(false)}></button>{/if}
<div class="pull" class:out={pulled.current > 0} style:translate="0 {pulled.current * drawer}px" style:--safe="{safe}px">
  <nav class="drawer" bind:clientHeight={drawer} inert={!open} aria-label="Menu" class:shut={pulled.current <= 0} style:min-width="{Math.max(220, width + 14)}px">
    {#if onopen}
      <button class="line" onclick={() => pick(onopen)}>
        <FolderOpen size={19} strokeWidth={1.75} /><span>Open</span><ChevronRight size={16} strokeWidth={1.75} />
      </button>
    {/if}
    {#if onpresets}
      <button class="line" onclick={() => pick(onpresets)}>
        <ListRestart size={19} strokeWidth={1.75} /><span>Setlists</span><ChevronRight size={16} strokeWidth={1.75} />
      </button>
    {/if}
    <button class="line" onclick={chooseTheme}>
      {#if dark}<Sun size={19} strokeWidth={1.75} />{:else}<Moon size={19} strokeWidth={1.75} />{/if}
      <span>{dark ? 'Light theme' : 'Dark theme'}</span>
    </button>
    <button class="line" onclick={() => pick(onsettings)}>
      <Settings size={19} strokeWidth={1.75} /><span>Settings</span><ChevronRight size={16} strokeWidth={1.75} />
    </button>
    {#if version}<p class="version">glitchRx {version}</p>{/if}
  </nav>
  <!-- The drag is the finger's way to do what the button inside does. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="tab name"
    style:width="{width}px"
    style:height="{h}px"
    style:--flare="{curve.s.toFixed(2)}px"
    style:--cap-pad="{h - depth}px {CURVE}px 4px 12px"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
  >
    <HangingTab id="tab-pull" w={width} {h} visible={depth}>
      <h1 bind:clientWidth={words}>glitchRx</h1>
      <button class="handle" aria-expanded={open} aria-label="Menu" onclick={(e) => e.detail === 0 && settle(!open)}>
        <span class={['chevron', { up: open }]}><ChevronDown size={16} strokeWidth={2} /></span>
      </button>
    </HangingTab>
  </div>
</div>

<style>
  .pull {
    position: absolute;
    z-index: 2;
    top: 0;
    left: 0;
  }

  .behind {
    position: fixed;
    inset: 0;
    z-index: 1;
    background: rgb(0 0 0 / 0.28);
  }

  .name {
    position: relative;
    --tab-face: #1d2021;
    color: #d5c4a1;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    -webkit-touch-callout: none;
  }

  .name :global(.words) {
    min-width: 0;
    max-width: 100%;
    gap: 0;
  }

  h1 {
    font-size: 1.08rem;
    white-space: nowrap;
  }

  /* The arrow is small, and what takes the finger is not: from just over
     the name's end to the tab's own (26px: CURVE). */
  .handle {
    flex: none;
    display: flex;
    align-items: center;
    height: var(--bar-h);
    margin: 0 -26px 0 -8px;
    padding: 0 26px 0 12px;
  }

  .chevron {
    flex: none;
    display: inline-flex;
    opacity: 0.7;
    transition: rotate 0.24s;
  }
  .chevron.up {
    rotate: 180deg;
  }

  /* The tab's color in both themes: the tab hangs from its foot. */
  .drawer {
    position: absolute;
    bottom: 100%;
    left: 0;
    padding: calc(var(--safe) + 8px) 0 2px env(safe-area-inset-left);
    background: #1d2021;
    color: #d5c4a1;
    border-bottom-right-radius: 14px;
    /* Its shadow falls to the right only: below hangs the tab. */
    box-shadow:
      inset -1px -1px 0 rgb(255 255 255 / 0.08),
      5px 0 10px -3px rgb(0 0 0 / 0.5);
  }
  /* Shut, it is just off the screen, where its shadow would still show. */
  .drawer.shut {
    box-shadow: none;
  }
  /* More of it above, for a pull past its end. */
  .drawer::before {
    content: '';
    position: absolute;
    inset: auto 0 100%;
    height: 60px;
    background: inherit;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    height: 46px;
    padding: 0 14px 0 16px;
    color: inherit;
    text-align: left;
    white-space: nowrap;
  }
  /* Neither is drawn as a button (app.css gives buttons a face). */
  .handle,
  .handle:hover:not(:disabled),
  .line,
  .line:hover:not(:disabled) {
    background: none;
    box-shadow: none;
  }
  .line span {
    flex: 1;
  }
  .line :global(svg:first-child) {
    color: #b8bb26;
  }
  .line:active:not(:disabled) {
    background: rgb(255 255 255 / 0.07);
  }

  .version {
    margin: 4px 16px 8px;
    font-size: 0.78rem;
    color: #928374;
  }

  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
</style>
