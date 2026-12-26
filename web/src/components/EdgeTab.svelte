<!-- RX-UI: the add tab, a near copy of photoRx's. -->
<script lang="ts">
  // The add tab (D-86). On phones, adding a jam starts from a tab on the
  // screen's right edge, shaped like the iPhone's Camera Control overlay
  // (Phil, 2026-11-27). Tucked away, a sliver of it shows with a small
  // chevron beside it; pulled out (or tapped), it is a green tab with a
  // plus. The plus opens a glass column sliding out leftwards: the effect
  // groups. Picking one sends its effects out leftwards from that button
  // in a glass row (Phil, 2026-12-03, a trial: before, a second column;
  // the row keeps the column short whatever a group holds), scrolling
  // sideways when they do not fit. Picking an effect adds the jam.
  //
  // On a desktop too, on the jam panel's right edge, in place of the
  // effect rail (Phil, 2026-12-19, undoing D-87; photoRx 0.17.0 first). A
  // mouse brings the tab out by resting on the edge a moment (hover
  // intent: just passing does nothing), and it goes back a moment after
  // the mouse leaves; the plus and the groups are clicked, as they are
  // tapped on a phone. The tools row stays over the panel, clear of the
  // photo.
  //
  // It lives in StepStack, which knows how to add a jam, but its markup is
  // moved to <body> (a portal): the jam panel clips what it holds and is a
  // stacking layer of its own, and the scrim and columns must cover the
  // whole screen.
  import { tick, untrack } from 'svelte';
  import { Spring, prefersReducedMotion } from 'svelte/motion';
  import { MediaQuery } from 'svelte/reactivity';
  import Plus from '@lucide/svelte/icons/plus';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import { app } from '../lib/app.svelte';
  import { groupIconFor, iconFor } from '../lib/icons';
  import { groupEffects } from '../lib/palette';
  import { TAB, TAB_FOOT, TAB_HEIGHT, clearsTop, crowdsTop, settlesOut, tabPath } from '../lib/edgetab';
  import { edgeTab } from '../lib/edgetab.svelte';
  import { hoverScroll } from '../lib/hoverscroll';

  let {
    anchor,
    away,
    top,
    onpick,
  }: {
    /** The jam panel's area: the tab sits at its foot, on the right. */
    anchor: HTMLElement | undefined;
    /** Not now: Edit mode, or painting a mask or a pull. */
    away: boolean;
    /** The cards above the jams, which the tab keeps clear of. */
    top?: HTMLElement;
    onpick: (effect: string) => void;
  } = $props();

  const groups = $derived(groupEffects(app.effects));
  const hasJams = $derived(app.recipe.steps.length > 0);
  const phone = new MediaQuery('max-width: 760px');
  /** A mouse, or a trackpad: the tab comes out on hover. */
  const hover = new MediaQuery('(hover: hover) and (pointer: fine)');

  /** Moves the element to <body> while it lives (see above). */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return () => node.remove();
  }

  // -- Where it sits ---------------------------------------------------------

  // Its foot sits above the status bar. The jam panel must be tall enough
  // to hold it: not when pulled down to its grabber.
  let bottom = $state(0);
  /** The panel's left edge on a desktop: the tools row stops there. */
  let left = $state(0);
  let fits = $state(false);
  $effect(() => {
    const el = anchor;
    const cards = top;
    if (!el) return;
    let settling: ReturnType<typeof setTimeout> | undefined;
    // Clear of the cards at the top, it shows. Where a short screen has the
    // panel rest closer than that, it still shows, and they make room only
    // if it is truly beside them (`tight`). Dragged down, it leaves before
    // it reaches them, and it does not flash by as the panel settles.
    let near = false;
    const place = (h: number) => {
      clearTimeout(settling);
      // The foot of the last one showing: a folded Pictures or Sounds card
      // still leaves its gap, which is no card to keep clear of.
      const last = ([...(cards?.children ?? [])] as HTMLElement[]).filter((c) => c.offsetHeight > 0).at(-1);
      const end = last ? last.offsetTop + last.offsetHeight : 0;
      if (clearsTop(h, end)) {
        fits = true;
        near = edgeTab.tight = false;
      } else if (h < TAB_HEIGHT + 24) fits = false;
      else if (el.closest('.grabbing')) fits = fits && near && (edgeTab.tight || !crowdsTop(h, end));
      else
        settling = setTimeout(() => {
          fits = near = true;
          edgeTab.tight = crowdsTop(h, end);
        }, 150);
    };
    const measure = () => {
      // The panel's own box, which the opened bottom bar does not shorten as
      // it does the list: the tab stays put, and the bar slides over it.
      const r = (el.closest('.sheet-body') ?? el).getBoundingClientRect();
      bottom = Math.max(0, window.innerHeight - r.bottom);
      left = phone.current ? 0 : Math.max(0, r.left);
      place(r.height);
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    if (cards) ro.observe(cards);
    window.addEventListener('resize', measure);
    return () => {
      clearTimeout(settling);
      ro.disconnect();
      window.removeEventListener('resize', measure);
    };
  });

  const present = $derived(!away && fits && groups.length > 0);
  /** Wholly under the opened bottom bar: not for the keyboard either. */
  const hidden = $derived(!edgeTab.open && edgeTab.covered >= TAB_HEIGHT + 14);

  // -- Out and tucked away ---------------------------------------------------

  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending = false;
  function later(fn: () => void, ms: number) {
    clearTimeout(timer);
    pending = true;
    timer = setTimeout(() => {
      pending = false;
      fn();
    }, ms);
  }
  function cancelLater() {
    clearTimeout(timer);
    pending = false;
  }

  /** Bumped to replay the chevron's three nudges. */
  let nudges = $state(0);

  /**
   * Focus from a keyboard or a screen reader is on the tab or its columns.
   * It must not tuck away from under them, so the automatic tuck waits
   * until focus leaves. Focus from a tap does not count (`:focus-visible`
   * is false for it), or a tapped + on Android would never go back.
   */
  let held = false;

  function focusIn(e: FocusEvent) {
    held = (e.target as Element).matches(':focus-visible');
    if (held && pending && !edgeTab.open) cancelLater();
  }

  function focusOut(e: FocusEvent) {
    const into = e.relatedTarget as Node | null;
    if (into && (e.currentTarget as Element).contains(into)) return;
    const was = held;
    held = false;
    // Focus left while the tab sat out: the usual pause, then back.
    if (was && !pending && edgeTab.shown && hasJams && !edgeTab.open) later(() => show(false, true), 4000);
  }

  /**
   * Out, or tucked away (`gentle`: going back on its own, slower and even).
   * With no jams yet it stays out, as adding one is the first thing to do;
   * out and unused, it goes back after a few seconds.
   */
  function show(out: boolean, gentle = false) {
    cancelLater();
    out = present && (out || !hasJams);
    if (!out && edgeTab.shown) nudges++;
    edgeTab.gentle = gentle && !out;
    edgeTab.drag = null;
    edgeTab.shown = out;
    if (out && hasJams && !edgeTab.open && !held) later(() => !edgeTab.open && show(false, true), 4000);
  }

  // Coming and going with Edit mode, painting, the panel's height.
  $effect(() => {
    const here = present;
    untrack(() => {
      if (!here) setOpen(false, false);
      show(false);
    });
  });

  // The photo gone (the server closed it): the palette shuts.
  $effect(() => {
    if (!app.doc) untrack(() => edgeTab.open && setOpen(false, false));
  });

  // The last jam gone: out again. The first one arrived (a setlist, say)
  // while it was out: it goes back after the usual pause.
  $effect(() => {
    const any = hasJams;
    untrack(() => {
      if (!any) show(true);
      else if (edgeTab.shown && !edgeTab.open && !pending) show(true);
    });
  });

  // -- Hover (a desktop) -----------------------------------------------------

  /** How long the mouse rests on the edge before the tab comes out. */
  const HOVER_MS = 120;
  /** How long after the mouse leaves before it goes back. */
  const LEAVE_MS = 1200;
  let hoverTimer: ReturnType<typeof setTimeout> | undefined;
  let hovering = false;

  function hoverIn(e: PointerEvent) {
    if (e.pointerType !== 'mouse' || !hover.current || !present) return;
    hovering = true;
    cancelLater();
    if (edgeTab.shown) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      if (!hovering) return;
      show(true);
      cancelLater(); // out for as long as the mouse stays
    }, HOVER_MS);
  }

  function hoverOut(e: PointerEvent) {
    if (e.pointerType !== 'mouse' || !hover.current) return;
    hovering = false;
    clearTimeout(hoverTimer);
    if (edgeTab.shown && hasJams && !edgeTab.open && !held && !drag) {
      later(() => !edgeTab.open && !hovering && show(false, true), LEAVE_MS);
    }
  }

  // -- The palette -----------------------------------------------------------

  /** The group picked in the first column. */
  let picked = $state<string | null>(null);
  /** The group the second column lists: kept while that column slides away. */
  let listed = $state<string | null>(null);
  const listedGroup = $derived(groups.find((g) => g.id === listed));

  function setOpen(on: boolean, tuck = true) {
    cancelLater();
    edgeTab.open = on;
    if (on) return;
    picked = null;
    // Back into the edge, just behind the columns; not from under a
    // keyboard's focus (Escape leaves it on the tab), which tucks it once
    // focus moves on.
    if (tuck && hasJams && !(held && document.activeElement === tab)) later(() => show(false, true), 120);
  }

  /** The group buttons, to find where the picked one sits. */
  const groupButtons: Record<string, HTMLButtonElement> = {};
  /** The middle of the picked group's button, from the top of the screen. */
  let rowY = $state(0);

  /** Lines the row up with the picked group's button. */
  function placeRow() {
    const b = picked ? groupButtons[picked] : undefined;
    if (!b) return;
    const r = b.getBoundingClientRect();
    rowY = r.top + r.height / 2;
  }

  // Fades at the row's ends where it scrolls on (Phil, 2026-12-03): a
  // hint that there is more, as iOS lists do. Worked out from the scroll
  // position. The row runs right to left (row-reverse), so its scroll
  // starts at the right: scrollLeft is 0 there and negative leftwards.
  let strip = $state<HTMLDivElement>();
  let moreLeft = $state(false);
  let moreRight = $state(false);

  function fades() {
    if (!strip) return;
    const far = strip.scrollWidth - strip.clientWidth;
    const at = Math.abs(strip.scrollLeft);
    moreRight = at > 1;
    moreLeft = at < far - 1;
  }

  function pickGroup(id: string) {
    picked = picked === id ? null : id;
    if (picked) {
      listed = picked;
      placeRow();
      // The new list is laid out on the next tick; start at its first
      // effect, by the button.
      tick().then(() => {
        if (strip) strip.scrollLeft = 0;
        fades();
      });
    }
  }

  function pickEffect(id: string) {
    onpick(id);
    setOpen(false);
  }

  // -- Pressing and dragging -------------------------------------------------

  // Pressed, the tab gives (pushed into the edge, as the real button
  // clicks) and springs back with the faintest bounce.
  const width = new Spring<number>(TAB.width, { stiffness: 0.3, damping: 0.7 });
  const press = (on: boolean) => width.set(on ? TAB.pressed : TAB.width, { instant: prefersReducedMotion.current });
  const outline = $derived(tabPath(width.current));
  /** Its curved edge alone, without the side on the screen's edge. */
  const curved = $derived(outline.replace(/ Z$/, ''));

  // A drag on the chevron pulls the tab out; one on the tab pushes it back.
  // It follows the finger; let go, it settles where settlesOut says.
  const travel = TAB.width - TAB.sliver;
  let drag: { x0: number; from: number; lx: number; lt: number; vx: number } | null = null;
  /** A drag happened: the click that follows is not a tap. */
  let dragged = false;

  function down(e: PointerEvent, from: number) {
    dragged = false;
    if (!hasJams || edgeTab.open) return; // nothing to tuck it away for
    drag = { x0: e.clientX, from, lx: e.clientX, lt: e.timeStamp, vx: 0 };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = drag.x0 - e.clientX; // towards the middle
    if (!dragged && Math.abs(dx) < 6) return;
    if (!dragged) {
      dragged = true;
      cancelLater();
      edgeTab.gentle = false;
    }
    edgeTab.drag = Math.min(1, Math.max(0, drag.from + dx / travel));
    if (e.timeStamp > drag.lt) drag.vx = (drag.lx - e.clientX) / (e.timeStamp - drag.lt);
    drag.lx = e.clientX;
    drag.lt = e.timeStamp;
  }

  function up(e: PointerEvent) {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (!dragged) return; // a tap: the click handles it
    // Held still before letting go: no flick.
    const vx = e.timeStamp - d.lt > 80 ? 0 : d.vx;
    show(settlesOut(edgeTab.drag ?? d.from, vx));
  }

  let tab = $state<HTMLButtonElement>();

  function tabClick(e: MouseEvent) {
    if (dragged) {
      dragged = false;
      return;
    }
    // A key has no pointer: give it the same press.
    if (e.detail === 0) {
      press(true);
      setTimeout(() => press(false), 90);
    }
    setOpen(!edgeTab.open);
  }

  function peekClick(e: MouseEvent) {
    if (dragged) {
      dragged = false;
      return;
    }
    show(true);
    if (e.detail === 0) tab?.focus({ preventScroll: true });
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && edgeTab.open) setOpen(false);
  }}
/>

<!-- The overlay is moved to <body>; this placeholder stays behind. -->
<div class="home">
  <div
    class="edge"
    onfocusin={focusIn}
    onfocusout={focusOut}
    class:present
    class:shown={edgeTab.shown}
    inert={hidden}
    class:open={edgeTab.open}
    class:picked={picked !== null}
    class:dragging={edgeTab.drag !== null}
    class:gentle={edgeTab.gentle}
    style:--reveal={edgeTab.drag ?? undefined}
    style:--bottom="{bottom}px"
    style:--left="{left}px"
    style:--tab-w="{TAB.width}px"
    style:--tab-h="{TAB_HEIGHT}px"
    style:--tab-foot="{TAB_FOOT}px"
    style:--flare="{TAB.flare}px"
    style:--sliver="{TAB.sliver}px"
    {@attach portal}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scrim" onclick={() => setOpen(false)}></div>

    <!-- Rebuilt for each group picked, so each one slides out afresh. -->
    {#key listed}
      <nav
        class="row effects"
        style:--row-y="{rowY}px"
        aria-label="{listedGroup?.label ?? ''} effects"
        inert={!edgeTab.open || picked === null}
      >
        <div class="strip" class:more-left={moreLeft} class:more-right={moreRight} bind:this={strip} onscroll={fades} {@attach hoverScroll}>
          {#if listedGroup}
            {#each listedGroup.effects as e (e.id)}
              {@const Icon = iconFor(e.id)}
              <button class="it" onclick={() => pickEffect(e.id)} title={e.summary} disabled={!app.config}>
                <Icon size={22} strokeWidth={1.75} />
                <span>{e.id}</span>
              </button>
            {/each}
          {/if}
        </div>
      </nav>
    {/key}

    <nav class="col groups" aria-label="Effect groups" inert={!edgeTab.open} onscroll={placeRow}>
      {#each groups as g (g.id)}
        {@const Icon = groupIconFor(g.id)}
        <button
          class="it"
          bind:this={groupButtons[g.id]}
          class:on={picked === g.id}
          aria-pressed={picked === g.id}
          title={g.about}
          onclick={() => pickGroup(g.id)}
        >
          <Icon size={22} strokeWidth={1.75} />
          <span>{g.label}</span>
        </button>
      {/each}
    </nav>

    <button
      class="peek"
      aria-label="Show the add tab"
      tabindex={present && !edgeTab.shown ? 0 : -1}
      onpointerenter={hoverIn}
      onpointerleave={hoverOut}
      onpointerdown={(e) => down(e, 0)}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={up}
      onclick={peekClick}
    >
      {#key nudges}
        <span class="chev"><ChevronLeft size={16} strokeWidth={2.25} /></span>
      {/key}
    </button>

    <button
      bind:this={tab}
      class="tab"
      class:off={!app.doc}
      disabled={!app.doc}
      title={app.doc ? undefined : 'Open a photo to add jams'}
      aria-label={edgeTab.open ? 'Close' : 'Add a jam'}
      aria-expanded={edgeTab.open}
      tabindex={present && edgeTab.shown ? 0 : -1}
      onpointerdown={(e) => {
        press(true);
        cancelLater();
        down(e, 1);
      }}
      onpointermove={move}
      onpointerup={(e) => {
        press(false);
        up(e);
      }}
      onpointercancel={(e) => {
        press(false);
        up(e);
      }}
      onpointerenter={hoverIn}
      onpointerleave={(e) => {
        press(false);
        hoverOut(e);
      }}
      onclick={tabClick}
    >
      <svg class="shape" width={width.current} height={TAB_HEIGHT} viewBox="0 0 {width.current} {TAB_HEIGHT}" aria-hidden="true">
        <!-- Lit from above, as the top bar's green tab (rx-ui's depth.css,
             whose stops these are): its side, its face, the dome, and the light
             along the upper curve, gone soon after the straight side starts. -->
        <defs>
          <clipPath id="add-tab-clip"><path d={outline} /></clipPath>
          <linearGradient id="add-tab-lit" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="0" y2={TAB.flare * 1.7}>
            <stop offset="0" class="lit-top" />
            <stop offset="1" class="no-light" />
          </linearGradient>
          <linearGradient id="add-tab-dome" x1="0" x2="0" y1="0" y2="1">
            <stop offset="0" class="up-top" />
            <stop offset="0.5" class="no-light" />
            <stop offset="0.5" class="no-shade" />
            <stop offset="1" class="up-foot" />
          </linearGradient>
        </defs>
        <path class="under" d={outline} />
        <path d={outline} />
        <path class="dome" d={outline} />
        <g clip-path="url(#add-tab-clip)"><path class="lit" stroke="url(#add-tab-lit)" d={curved} /></g>
      </svg>
      <span class="glyph" style:right="{width.current / 2}px"><Plus size={22} strokeWidth={2.4} /></span>
    </button>
  </div>
</div>

<style>
  .home {
    display: contents;
  }

  /* A layer over the whole screen; only its pieces take touches. It hides
     whatever lies past the right edge, where the tucked tab waits.
     Timings: Phil found the first ones a touch quick and the second a
     touch slow, and settled between (2026-11-28). */
  .edge {
    --ease-out: cubic-bezier(0.32, 0.72, 0, 1); /* an iOS sheet's settle */
    --ease-in: cubic-bezier(0.4, 0, 0.9, 0.6);
    --ease-even: cubic-bezier(0.37, 0, 0.63, 1); /* a sine in and out */
    --col-w: 72px;
    --foot: calc(var(--bottom) + var(--tab-foot));
    /* How far out the tab is: 0 tucked (the sliver showing), 1 out; a
       drag sets it inline. */
    --reveal: 0;
    position: fixed;
    inset: 0;
    z-index: 50;
    overflow: hidden;
    pointer-events: none;
    transition:
      opacity 0.2s ease,
      visibility 0s linear 0.2s;
  }

  .edge.shown {
    --reveal: 1;
  }

  .edge:not(.present) {
    opacity: 0;
    visibility: hidden;
  }

  .edge.present {
    /* Back under the opened bar once the columns have slid away. */
    transition:
      opacity 0.2s ease,
      z-index 0s linear 0.36s;
  }

  /* The palette is over the opened bottom bar (51); the tab is under it. */
  .edge.open {
    z-index: 52;
    transition: opacity 0.2s ease;
  }

  /* -- The scrim ------------------------------------------------------------ */

  .scrim {
    position: absolute;
    inset: 0;
    background: rgb(0 0 0 / 0);
    transition: background 0.32s ease;
  }

  /* Darker since the effects row (Phil, 2026-12-03): the glass bars
     stand out from the page behind. */
  .open .scrim {
    background: rgb(0 0 0 / 0.42);
    pointer-events: auto;
  }

  /* -- The tab -------------------------------------------------------------- */

  .tab {
    position: absolute;
    right: 0;
    bottom: var(--foot);
    z-index: 4;
    --light: var(--green-light);
    --shade: var(--green-shade);
    --curve: var(--scan-curve);
    --lit: var(--scan-lit);
    width: var(--tab-w);
    height: var(--tab-h);
    min-height: 0;
    padding: 0;
    border-radius: 0;
    background: none;
    pointer-events: auto;
    transform: translateX(calc((1 - var(--reveal)) * (var(--tab-w) - var(--sliver))));
    transition: transform 0.36s var(--ease-out);
  }

  /* The global press fade and hover fill; the tab shows its own press. */
  .tab:active:not(:disabled),
  .tab:hover:not(:disabled) {
    opacity: 1;
    background: none;
  }

  /* No photo open: nothing to add a jam to. Gray, as a key that is off. */
  .tab.off {
    opacity: 1;
    cursor: default;
  }
  .tab.off .shape {
    filter: grayscale(1) opacity(0.45);
  }

  .tab:focus-visible {
    outline: none;
  }

  .tab:focus-visible path:not(.under, .dome, .lit) {
    stroke: var(--fg);
    stroke-width: 2px;
  }

  /* Tucked away, the sliver is only a hint; the chevron takes the touch. */
  .edge:not(.shown):not(.dragging) .tab {
    pointer-events: none;
  }

  /* Going back on its own: slower and even. */
  .gentle .tab {
    transition: transform 0.5s var(--ease-even);
  }

  /* The outline, its right side on the edge; the shadow falls inwards. */
  .shape {
    position: absolute;
    top: 0;
    right: 0;
    overflow: visible;
    filter: drop-shadow(0 2px 6px rgb(0 0 0 / 0.25));
  }

  .shape path {
    fill: var(--accent);
  }

  .shape .under {
    fill: rgb(0 0 0 / var(--key-edge));
    transform: translateY(var(--key-dy));
  }

  .shape .dome {
    fill: url(#add-tab-dome);
  }

  /* Half of it shows, inside the edge. */
  .shape .lit {
    fill: none;
    stroke-width: 2px;
  }

  /* The plus, centered on the tab however far it is pressed in; it turns
     into an X while the palette is open. */
  .glyph {
    position: absolute;
    top: 50%;
    display: flex;
    translate: 50% -50%;
    color: var(--accent-fg);
    transition: rotate 0.32s var(--ease-out);
  }

  .open .glyph {
    rotate: 135deg;
  }

  /* -- The chevron ---------------------------------------------------------- */

  .peek {
    position: absolute;
    right: 0;
    bottom: var(--foot);
    z-index: 3;
    width: 26px;
    height: var(--tab-h);
    min-height: 0;
    padding: 0 3px 0 0;
    border-radius: 0;
    background: none;
    justify-content: flex-end;
    color: var(--accent);
    touch-action: none;
    pointer-events: auto;
    /* Gone at once as the tab comes out... */
    opacity: calc(1 - 3 * var(--reveal));
    transition: opacity 0.15s ease;
  }

  .peek:active:not(:disabled),
  .peek:hover:not(:disabled) {
    opacity: calc(1 - 3 * var(--reveal));
    background: none;
  }

  /* ...and back once the tab has settled into the edge. */
  .edge:not(.shown) .peek {
    transition: opacity 0.25s ease 0.4s;
  }

  .shown .peek {
    pointer-events: none;
  }

  .chev {
    display: flex;
    opacity: 0.55;
    /* A nudge towards the middle, the way it pulls: three times, starting
       once it has faded in, then still. */
    animation: nudge 1.6s ease-in-out 0.6s 3;
  }

  @keyframes nudge {
    50% {
      opacity: 1;
      transform: translateX(-3px);
    }
  }

  /* Under a finger nothing eases: it follows the finger. */
  .dragging .tab,
  .dragging .peek {
    transition: none;
  }

  /* -- The columns ---------------------------------------------------------- */

  .col {
    position: absolute;
    bottom: calc(var(--foot) + var(--flare));
    width: var(--col-w);
    /* Clear of the top bar; Audio's nine fit on an iPhone 13 in Safari. */
    max-height: calc(100% - var(--foot) - var(--flare) - 56px);
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: none;
    padding: 6px;
    border-radius: 22px;
    background: color-mix(in srgb, var(--card) 86%, transparent);
    backdrop-filter: saturate(180%) blur(22px);
    box-shadow: var(--raised);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  /* The groups: just left of the tab, in from past the edge, behind it. */
  /* Room above the first group and under the last, so a row out of either
     end meets the column's straight side, clear of its rounded corners
     (Phil, 2026-12-03). */
  .groups {
    padding-block: 20px;
    right: calc(var(--tab-w) + 8px);
    z-index: 2;
    transform: translateX(calc(100% + var(--tab-w) + 40px));
    transition: transform 0.26s var(--ease-in) 0.04s;
  }

  .open .groups {
    transform: none;
    pointer-events: auto;
    transition: transform 0.38s var(--ease-out);
  }

  /* The effects: a row out from behind the picked group's button,
     leftwards, centered on it (kept clear of the top bar and the tab's
     foot). The first effect sits next to the button (row-reverse), so
     the row reads outwards from where the thumb is, and a long one
     scrolls sideways from there. */
  /* Flush against the groups' column, out of it (Phil, 2026-12-03: no gap). */
  .row {
    position: absolute;
    top: clamp(96px, var(--row-y), calc(100% - var(--foot) - 40px));
    right: calc(var(--tab-w) + 8px + var(--col-w));
    /* Out to 6px from the screen's left edge (a desktop: the panel's).
       With 50px buttons, five fit on a 390px-wide phone (an iPhone 13);
       longer rows scroll. */
    max-width: calc(100% - var(--left) - var(--tab-w) - var(--col-w) - 14px);
    padding: 4px;
    /* Square where it meets the column, so it reads as coming out of it. */
    border-radius: 20px 0 0 20px;
    background: color-mix(in srgb, var(--card) 86%, transparent);
    backdrop-filter: saturate(180%) blur(22px);
    box-shadow: var(--raised);
  }

  /* The scrolling part, inside the glass so the glass's own edges stay
     crisp while the buttons fade at the ends. */
  .strip {
    display: flex;
    flex-direction: row-reverse;
    overflow-x: auto;
    overflow-y: hidden;
    overscroll-behavior: contain;
    scrollbar-width: none;
    border-radius: 16px 0 0 16px;
    --fade-l: 0px;
    --fade-r: 0px;
    mask-image: linear-gradient(
      to right,
      transparent,
      #000 var(--fade-l),
      #000 calc(100% - var(--fade-r)),
      transparent
    );
  }

  .strip::-webkit-scrollbar {
    display: none;
  }

  .strip.more-left {
    --fade-l: 22px;
  }

  .strip.more-right {
    --fade-r: 22px;
  }

  /* 50px each, a long name ("paulstretch") widening its own button just
     enough to keep a little room either side, rather than all of them. */
  .row .it {
    min-width: 50px;
    padding-inline: 4px;
    font-size: 0.62rem;
  }

  .row .it span {
    max-width: none;
    overflow: visible;
  }

  /* Out of the column, whole (Phil, 2026-12-03: the bar slides out as
     it is, already filled, neither unrolled nor uncovered): no clip, just
     the whole row moving leftwards from under the column, which covers
     its first stretch (a shift no wider than the column, so it never
     shows past it), fading in on the way. Played on each group picked
     (the row is rebuilt then); closing slides it back. */
  .effects {
    z-index: 1;
    transform: translate(var(--col-w), -50%);
    opacity: 0;
    transition:
      transform 0.22s var(--ease-in),
      opacity 0.18s ease 0.04s;
  }

  .open.picked .effects {
    transform: translate(0, -50%);
    opacity: 1;
    pointer-events: auto;
    transition: none;
    /* Half a second out (Phil, 2026-12-03; was 0.36s). */
    animation:
      slide-out 0.5s var(--ease-out),
      fade-in 0.26s ease;
  }

  @keyframes slide-out {
    from {
      transform: translate(var(--col-w), -50%);
    }
  }

  @keyframes fade-in {
    from {
      opacity: 0;
    }
  }

  .it {
    flex: none;
    flex-direction: column;
    gap: 4px;
    min-height: 0;
    padding: 9px 2px 7px;
    border-radius: 15px;
    background: none;
    font-size: 0.66rem;
    font-weight: 400;
    line-height: 1.1;
    color: var(--fg);
    transition:
      opacity 0.2s ease,
      background 0.16s ease,
      box-shadow 0.16s ease;
  }

  /* The icons are lamps, as a glowing key's (rx-ui's .raised.glow): dim, and
     lit for the open group or under the finger. */
  .it :global(svg) {
    flex: none;
    color: color-mix(in srgb, var(--accent) 62%, transparent);
    transition:
      color 0.1s,
      filter 0.1s;
  }

  .it.on :global(svg),
  .it:active:not(:disabled) :global(svg) {
    color: var(--accent);
    filter: drop-shadow(0 0 3px var(--accent)) drop-shadow(0 0 7px color-mix(in srgb, var(--accent) 60%, transparent));
  }

  @media (hover: hover) {
    .it:hover:not(:disabled, .on, :active) :global(svg) {
      color: var(--accent);
      filter: drop-shadow(0 0 3px var(--accent));
    }
  }

  .it span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .it:active:not(:disabled) {
    opacity: 1;
    background: rgb(0 0 0 / 0.22);
    box-shadow: inset 1px 2px 4px rgb(0 0 0 / 0.35);
  }

  /* The open group, pressed in: a shade darker than the bar, with shade
     under its top edge and a thin light along the bottom, like a key held
     down. The others fade back a little. */
  .it.on,
  .it.on:hover:not(:disabled) {
    background: var(--open-face);
    box-shadow: var(--open-shade);
  }

  .groups .it {
    padding-block: 8px 6px;
  }

  .picked .groups .it:not(.on) {
    opacity: 0.62;
  }

  @media (prefers-reduced-motion: reduce) {
    .edge,
    .edge :global(*) {
      transition-duration: 0.01ms !important;
      transition-delay: 0s !important;
      animation: none !important;
    }
  }
</style>
