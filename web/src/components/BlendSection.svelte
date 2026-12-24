<!-- RX-UI: opacity and the mask list, a near copy of photoRx's. -->
<script lang="ts">
  // A step's blend settings: opacity, and the mask that decides where the
  // step's result shows. The mask is a list of components; tapping one
  // makes it active, and its handles (or its brush) work on the preview
  // (MaskPainter). The + row adds another; removing the last one removes
  // the mask, so the step shows everywhere again. A long press (or a
  // shift / cmd / ctrl click) selects several: opacity, feather, copy and
  // cut then act on all of them.
  //
  // Icons in place of switches (Phil, 2026-11-26, D-75): the venetian mask
  // beside each part switches that part off and on; the whole mask's is on
  // the step's header. The part being
  // edited also has the apple, which hides the red overlay (rubylith) to
  // show the picture, and a check that ends editing. Trash removes a part.
  import Paintbrush from '@lucide/svelte/icons/paintbrush';
  import Eraser from '@lucide/svelte/icons/eraser';
  import Blinds from '@lucide/svelte/icons/blinds';
  import CircleDot from '@lucide/svelte/icons/circle-dot';
  import SunMedium from '@lucide/svelte/icons/sun-medium';
  import RectangleHorizontal from '@lucide/svelte/icons/rectangle-horizontal';
  import Pipette from '@lucide/svelte/icons/pipette';
  import Sticker from '@lucide/svelte/icons/sticker';
  import VenetianMask from '@lucide/svelte/icons/venetian-mask';
  import PenTool from '@lucide/svelte/icons/pen-tool';
  import Spline from '@lucide/svelte/icons/spline';
  import Check from '@lucide/svelte/icons/check';
  import Plus from '@lucide/svelte/icons/plus';
  import Copy from '@lucide/svelte/icons/copy';
  import Scissors from '@lucide/svelte/icons/scissors';
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';
  import X from '@lucide/svelte/icons/x';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Apple from '@lucide/svelte/icons/apple';
  import { OFF_PATHS } from '../lib/icons';
  import MaskToggle from './MaskToggle.svelte';
  import Slashed from './Slashed.svelte';
  import { revealIn } from '../lib/scroll';
  import { app } from '../lib/app.svelte';
  import { SLIDER_STEPS } from '../lib/slider';
  import { type AddShape, SHAPE_LABEL, brushScale, featherScale, opDetail, opFeather, opOpacity, percent } from '../lib/mask';
  import type { JamGroup, MaskMode, MaskOp, MaskShape, StepState } from '../lib/types';
  import DualRange from './DualRange.svelte';

  // A jam's blend, or a group's (0.10.0): the same section, the same
  // mask tools; the group's blends the result of all its jams.
  let { step, group }: { step?: StepState; group?: JamGroup } = $props();

  const uid = $derived(step?.uid ?? group?.id ?? '');
  const mask = $derived(step ? step.mask : group?.mask);
  const ops = $derived(mask?.op ?? []);
  const editing = $derived(app.masking === uid);
  const opacity = $derived(step ? app.opacity(step) : group ? app.groupOpacity(group) : 1);
  const usable = $derived((step ? step.enabled : !group?.off) && !!app.doc);
  function setOpacity(v: number) {
    if (step) app.setOpacity(uid, v, false);
    else app.setGroupOpacity(uid, v, false);
  }

  const ICON: Record<MaskShape, typeof Paintbrush> = {
    brush: Paintbrush,
    linear: Blinds,
    radial: CircleDot,
    rect: RectangleHorizontal,
    path: PenTool,
    brightness: SunMedium,
    ellipse: CircleDot,
    color: Pipette,
    mask: VenetianMask,
    piece: Sticker,
  };
  const SHAPES: AddShape[] = ['brush', 'linear', 'radial', 'rect', 'path', 'brightness'];
  const MODES: { id: MaskMode; label: string }[] = [
    { id: 'add', label: 'Add' },
    { id: 'subtract', label: 'Subtract' },
    { id: 'intersect', label: 'Intersect' },
  ];
  /** While a pen path is being drawn. */
  const PLACING_HINT = 'Tap to add points; drag as you place one to curve its sides. Tap the first point to close.';

  /** The picked pen point on the active path, if it is this row's. */
  function penPicked(op: MaskOp): number[] | null {
    return op.shape === 'path' && app.penPoint !== null ? (op.points[app.penPoint] ?? null) : null;
  }

  /** The + menu under the list. */
  let adding = $state(false);
  function add(shape: AddShape) {
    adding = false;
    app.addComponent(uid, shape);
  }

  const isActive = (i: number) => editing && app.activeOp === i;
  const isSelected = (i: number) => editing && app.selected.includes(i);
  const several = $derived(editing && app.selected.length > 1);
  const plural = (n: number) => `${n} ${n === 1 ? 'part' : 'parts'}`;

  /** A row's second line: what it holds, and how it combines and blends if not the default. */
  function detail(op: MaskOp): string {
    const o = opOpacity(op);
    const f = opFeather(op);
    const mode = op.mode === 'add' ? '' : op.mode;
    return [opDetail(op), mode, o < 1 ? `${Math.round(o * 100)}%` : '', f > 0 ? `feather ${percent(f)}` : '']
      .filter(Boolean)
      .join(', ');
  }

  // Long press on a row adds it to the selection (touch has no shift key).
  // Moving the finger (scrolling the sheet) cancels it.
  const LONG_PRESS_MS = 450;
  let pressTimer: ReturnType<typeof setTimeout> | undefined;
  let pressAt: [number, number] | null = null;
  let longPressed = false;

  function pressStart(e: PointerEvent, i: number) {
    if (e.pointerType === 'mouse' || !usable) return;
    longPressed = false;
    pressAt = [e.clientX, e.clientY];
    clearTimeout(pressTimer);
    pressTimer = setTimeout(() => {
      longPressed = true;
      pressAt = null;
      app.toggleSelected(uid, i);
    }, LONG_PRESS_MS);
  }

  function pressMove(e: PointerEvent) {
    if (pressAt && Math.hypot(e.clientX - pressAt[0], e.clientY - pressAt[1]) > 8) pressEnd();
  }

  function pressEnd() {
    clearTimeout(pressTimer);
    pressAt = null;
  }

  function pick(e: MouseEvent, i: number) {
    // The long press already acted; this is the click that follows it.
    if (longPressed) return void (longPressed = false);
    if (e.shiftKey || e.metaKey || e.ctrlKey) app.toggleSelected(uid, i);
    // Tapping the open part closes it, as its check does (Phil,
    // 2026-11-26); with several selected, a tap first narrows to this one.
    else if (isActive(i) && !several) app.stopMasking();
    else app.selectComponent(uid, i);
  }

  /** A short confirmation beside the clipboard buttons. */
  let flash = $state('');
  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  function say(text: string) {
    flash = text;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (flash = ''), 1600);
  }

  function copy() {
    app.copyMaskOps(uid);
    say(`Copied ${plural(app.maskClipboard.length)}`);
  }

  function cut() {
    app.cutMaskOps(uid);
    say(`Cut ${plural(app.maskClipboard.length)}`);
  }

  // Bring the controls into view when editing starts (the phone sheet is short).
  let section = $state<HTMLElement>();
  $effect(() => {
    if (editing) revealIn(section);
  });

  const sliderPct = (t: number) => `${(t / SLIDER_STEPS) * 100}%`;
</script>

{#snippet addButtons()}
  <div class="adds" role="group" aria-label="Add to the mask">
    {#each SHAPES as shape (shape)}
      {@const Icon = ICON[shape]}
      <button class="button" onclick={() => add(shape)} disabled={!usable}>
        <Icon size={16} strokeWidth={1.75} />
        <span>{SHAPE_LABEL[shape]}</span>
      </button>
    {/each}
  </div>
{/snippet}

<!-- Inside the jam card's Toolbox (rx-ui's), which folds it. -->
<section class="group" aria-label={group ? 'Group blend' : 'Blend'} bind:this={section}>
  <!-- A jam's Toolbox has other sections beside this one; a group's has not. -->
  {#if !group}<h3 class="section-label">Blend</h3>{/if}

  <div class="row">
    <span class="lbl">Opacity</span>
    <input
      type="range"
      min="0"
      max="100"
      step="1"
      value={Math.round(opacity * 100)}
      style:--pct="{opacity * 100}%"
      oninput={(e) => setOpacity(Number(e.currentTarget.value) / 100)}
      onchange={() => app.commit()}
      aria-label="Opacity"
    />
    <span class="val">{Math.round(opacity * 100)}%</span>
  </div>

  {#if !mask}
    <div class="row">
      <span class="lbl">Mask</span>
      <span class="grow dim note">None: shows everywhere. Start one with:</span>
    </div>
    {@render addButtons()}
    {#if app.maskClipboard.length}
      <button class="plain add" onclick={() => app.pasteMaskOps(uid)} disabled={!usable}>
        <ClipboardPaste size={16} strokeWidth={1.75} />
        Paste {plural(app.maskClipboard.length)}
      </button>
    {/if}
  {:else}
    <div class="segmented" role="radiogroup" aria-label="Where the glitch shows">
      <button role="radio" aria-checked={!mask.invert} class:on={!mask.invert} onclick={() => app.updateMask(uid, { invert: false })}>
        Paint in
      </button>
      <button role="radio" aria-checked={!!mask.invert} class:on={!!mask.invert} onclick={() => app.updateMask(uid, { invert: true })}>
        Paint out
      </button>
    </div>
    <ul class="ops" aria-label="Mask components">
      {#each ops as op, i (i)}
        {@const Icon = ICON[op.shape]}
        {@const on = isActive(i)}
        {@const text = detail(op)}
        <!-- With the whole mask off, every part shows off (D-75). -->
        {@const partOff = !!op.off || !!mask.off}
        <li class:active={on} class:selected={isSelected(i)} class:off={partOff}>
          <div class="row head">
            <button
              class="pick"
              aria-pressed={isSelected(i)}
              onclick={(e) => pick(e, i)}
              onpointerdown={(e) => pressStart(e, i)}
              onpointermove={pressMove}
              onpointerup={pressEnd}
              onpointercancel={pressEnd}
              oncontextmenu={(e) => e.preventDefault()}
              disabled={!usable}
              title={on ? 'Tap to finish editing' : 'Edit this part (shift-click to select several)'}
            >
              <span class="glyph"><Icon size={16} strokeWidth={1.75} /></span>
              <span class="text">
                <span class="name">{SHAPE_LABEL[op.shape]}</span>
                {#if text}<span class="detail dim">{text}</span>{/if}
              </span>
            </button>
            <MaskToggle off={partOff} what="this part" onclick={() => app.toggleMaskOff(uid, i)} disabled={!usable} />
            {#if on}
              <button
                class="icon over"
                onclick={() => app.setTool({ show: !app.tool.show })}
                aria-pressed={app.tool.show}
                aria-label="Show the red overlay"
                title={app.tool.show ? 'Hide the red overlay to see the picture' : 'Show the red overlay'}
              >
                <!-- Filled with the overlay's red while it shows; hollow and struck through while hidden. -->
                {#if app.tool.show}<Apple size={17} strokeWidth={1.75} style="fill: var(--rubylith)" />{:else}<Slashed paths={OFF_PATHS.apple} size={17} />{/if}
              </button>
            {/if}
            <span class="grow"></span>
            <button class="icon danger" onclick={() => app.removeMaskOps(uid, [i])} title="Remove this part" aria-label="Remove {SHAPE_LABEL[op.shape]}">
              <Trash2 size={17} strokeWidth={1.75} />
            </button>
            {#if on}
              <button class="icon" onclick={() => app.stopMasking()} title="Done editing the mask (Enter)" aria-label="Done editing the mask">
                <Check size={18} strokeWidth={2} />
              </button>
            {/if}
          </div>

          {#if on}
            <!-- Opacity and feather side by side; with several selected,
                 they set all of them. -->
            <div class="blend2">
              <label>
                <span class="top"><span>Opacity</span><span class="val">{Math.round(opOpacity(op) * 100)}%</span></span>
                <input
                  type="range"
                  min="0"
                  max="100"
                  step="1"
                  value={Math.round(opOpacity(op) * 100)}
                  style:--pct="{opOpacity(op) * 100}%"
                  oninput={(e) => app.setOpsBlend(uid, { opacity: Number(e.currentTarget.value) / 100 }, false)}
                  onchange={() => app.commit()}
                  aria-label="Opacity of this part"
                />
              </label>
              <label>
                <span class="top"><span>Feather</span><span class="val">{percent(opFeather(op))}</span></span>
                <input
                  type="range"
                  min="0"
                  max={SLIDER_STEPS}
                  step="1"
                  value={featherScale.toSlider(opFeather(op))}
                  style:--pct={sliderPct(featherScale.toSlider(opFeather(op)))}
                  oninput={(e) => app.setOpsBlend(uid, { feather: featherScale.fromSlider(Number(e.currentTarget.value)) }, false)}
                  onchange={() => app.commit()}
                  aria-label="Feather of this part"
                  title="Softens this part's edges"
                />
              </label>
            </div>
            {#if several}
              <p class="note accent">Opacity and feather set all {app.selected.length} selected parts.</p>
            {/if}
            {#if op.shape === 'brush'}
              <div class="segmented" role="radiogroup" aria-label="Brush">
                <button role="radio" aria-checked={app.tool.tool === 'paint'} class:on={app.tool.tool === 'paint'} onclick={() => app.setTool({ tool: 'paint' })} title="Paint (B)">
                  <Paintbrush size={15} strokeWidth={1.75} /> Paint
                </button>
                <button role="radio" aria-checked={app.tool.tool === 'erase'} class:on={app.tool.tool === 'erase'} onclick={() => app.setTool({ tool: 'erase' })} title="Erase (E)">
                  <Eraser size={15} strokeWidth={1.75} /> Erase
                </button>
              </div>
              <div class="row sub">
                <span class="lbl">Size</span>
                <input
                  type="range"
                  min="0"
                  max={SLIDER_STEPS}
                  step="1"
                  value={brushScale.toSlider(app.tool.size)}
                  style:--pct={sliderPct(brushScale.toSlider(app.tool.size))}
                  oninput={(e) => app.setTool({ size: brushScale.fromSlider(Number(e.currentTarget.value)) })}
                  aria-label="Brush size"
                  title="Brush size ([ and ] keys)"
                />
                <span class="val">{percent(app.tool.size)}</span>
              </div>
              <div class="row sub">
                <span class="lbl">Hardness</span>
                <input
                  type="range"
                  min="0"
                  max="100"
                  step="1"
                  value={Math.round(app.tool.hardness * 100)}
                  style:--pct="{app.tool.hardness * 100}%"
                  oninput={(e) => app.setTool({ hardness: Number(e.currentTarget.value) / 100 })}
                  aria-label="Brush hardness"
                />
                <span class="val">{Math.round(app.tool.hardness * 100)}%</span>
              </div>
            {:else if op.shape === 'brightness'}
              <div class="row sub">
                <span class="lbl">Range</span>
                <DualRange
                  lo={Math.round(op.low * 100)}
                  hi={Math.round(op.high * 100)}
                  step={1}
                  labelLo="Darkest brightness included"
                  labelHi="Brightest brightness included"
                  oninput={(lo, hi) => app.updateMaskOp(uid, i, { low: lo / 100, high: hi / 100 }, false)}
                  onchange={() => app.commit()}
                />
                <span class="val">{Math.round(op.low * 100)}-{Math.round(op.high * 100)}</span>
              </div>
              <div class="row sub">
                <span class="lbl">Soft</span>
                <input
                  type="range"
                  min="0"
                  max="50"
                  step="1"
                  value={Math.round(op.soft * 100)}
                  style:--pct="{op.soft * 200}%"
                  oninput={(e) => app.updateMaskOp(uid, i, { soft: Number(e.currentTarget.value) / 100 }, false)}
                  onchange={() => app.commit()}
                  aria-label="Softness of the brightness range"
                />
                <span class="val">{Math.round(op.soft * 100)}</span>
              </div>
            {:else if op.shape === 'path'}
              {@const picked = penPicked(op)}
              {#if app.penPlacing}
                <div class="row sub">
                  <span class="grow note dim">{PLACING_HINT}</span>
                  <button class="button" onclick={() => app.finishPen()} title="Stop adding points (Enter)">
                    <Check size={15} strokeWidth={1.75} /> Finish
                  </button>
                </div>
              {:else if picked}
                <div class="row sub">
                  <span class="lbl">Point</span>
                  <span class="grow"></span>
                  <div class="segmented kind" role="radiogroup" aria-label="Point kind">
                    <button role="radio" aria-checked={picked.length !== 4} class:on={picked.length !== 4} onclick={() => picked.length === 4 && app.togglePenSmooth()} title="A sharp corner">Corner</button>
                    <button role="radio" aria-checked={picked.length === 4} class:on={picked.length === 4} onclick={() => picked.length !== 4 && app.togglePenSmooth()} title="Handles that curve its sides">
                      <Spline size={14} strokeWidth={1.75} /> Smooth
                    </button>
                  </div>
                  <button class="icon" onclick={() => app.removePenPoint()} disabled={op.points.length <= 1} title="Remove this point (Delete)" aria-label="Remove this point">
                    <X size={17} strokeWidth={1.75} />
                  </button>
                </div>
              {/if}
            {/if}
            <!-- How it joins the parts above it (Phil, 2026-11-26: tabs, not a menu). -->
            <div class="segmented" role="radiogroup" aria-label="How it combines">
              {#each MODES as m (m.id)}
                <button role="radio" aria-checked={op.mode === m.id} class:on={op.mode === m.id} onclick={() => app.setMaskOpMode(uid, i, m.id)}>{m.label}</button>
              {/each}
            </div>
          {/if}
        </li>
      {/each}
    </ul>

    {#if editing && ops.length > 1 && !several}
      <p class="note dim">Long-press a part (or shift-click) to select several.</p>
    {/if}

    <div class="row actions">
      <button class="plain add" onclick={() => (adding = !adding)} disabled={!usable} aria-expanded={adding}>
        <Plus size={16} strokeWidth={1.75} />
        Add mask
      </button>
      <span class="grow flash dim" aria-live="polite">{flash}</span>
      <button
        class="icon"
        onclick={copy}
        disabled={!usable || (editing && !app.selected.length)}
        title={editing ? 'Copy the selected parts' : 'Copy the whole mask'}
        aria-label="Copy"
      >
        <Copy size={17} strokeWidth={1.75} />
      </button>
      <button class="icon" onclick={cut} disabled={!editing || !app.selected.length} title="Cut the selected parts (paste them into another jam to move them)" aria-label="Cut">
        <Scissors size={17} strokeWidth={1.75} />
      </button>
      <button
        class="icon"
        onclick={() => app.pasteMaskOps(uid)}
        disabled={!usable || !app.maskClipboard.length}
        title={app.maskClipboard.length ? `Paste ${plural(app.maskClipboard.length)}` : 'Nothing copied yet'}
        aria-label="Paste"
      >
        <ClipboardPaste size={17} strokeWidth={1.75} />
      </button>
    </div>
    {#if adding || ops.length === 0}
      {@render addButtons()}
    {/if}
  {/if}
</section>

<style>
  .kind {
    flex: none;
  }

  .kind button {
    gap: 4px;
  }

  .group {
    border-top: var(--hairline);
    padding: 12px 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .row input[type='range'] {
    flex: 1;
    min-width: 0;
  }

  .lbl {
    flex: none;
    width: 5.2em;
    font-size: 0.9rem;
    font-weight: 500;
  }

  .val {
    flex: none;
    min-width: 4.5ch;
    text-align: right;
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
    color: var(--fg-dim);
  }

  .grow {
    flex: 1;
    min-width: 0;
  }

  .note {
    margin: 0;
    font-size: 0.8rem;
  }

  .adds {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 9px;
  }

  .adds button {
    flex-direction: column;
    gap: 2px;
    padding: 6px 4px;
    font-size: 0.78rem;
    color: var(--accent);
  }

  .ops {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ops li {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 6px 8px;
    --under: color-mix(in srgb, var(--fg) 8%, var(--card)); /* --fill on a card, opaque */
    background: var(--fill);
    border-radius: var(--radius);
    /* The outline is drawn inside, so selecting a row does not move it. */
    box-shadow: inset 0 0 0 1.5px transparent;
    transition: box-shadow 0.15s;
  }

  .ops li.selected {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }

  .ops li.active {
    padding-bottom: 10px;
  }

  /* Opacity and feather, side by side. */
  .blend2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .blend2 label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .blend2 .top {
    display: flex;
    justify-content: space-between;
    font-size: 0.85rem;
  }

  .blend2 .val {
    min-width: 0;
  }

  .note.accent {
    color: var(--accent);
  }

  .actions {
    gap: 2px;
  }

  .flash {
    font-size: 0.8rem;
    text-align: right;
    padding-right: 4px;
  }

  /* A part switched off, or the whole mask: still editable, dimmed. */
  .ops li.off .text,
  .ops li.off .glyph {
    opacity: 0.55;
  }

  /* The name makes the part active, and so does the rest of its top row:
     the name's ::after stretches over the row, under the row's controls
     (a "stretched link"; a button cannot hold buttons). */
  .head {
    position: relative;
  }

  .head .pick::after {
    content: '';
    position: absolute;
    inset: 0;
  }

  .head > :global(:not(.pick, .grow)) {
    position: relative;
    z-index: 1;
  }

  /* The row's name area: tap to make the component active. */
  .pick {
    -webkit-touch-callout: none;
    -webkit-user-select: none;
    user-select: none;
    flex: 0 1 auto;
    min-width: 0;
    justify-content: flex-start;
    gap: 8px;
    padding: 4px 2px;
    background: none;
    border: none;
    color: inherit;
    text-align: left;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
    line-height: 1.2;
  }

  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.8rem;
  }

  .ops .segmented button {
    gap: 6px;
  }

  .ops .row {
    gap: 8px;
  }

  .ops .icon {
    min-height: 30px;
    min-width: 30px;
    padding: 4px;
  }

  /* Trimmed rather than run under the switches on a narrow panel. */
  .name {
    font-size: 0.9rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .glyph {
    display: inline-flex;
    color: var(--accent);
  }

  .sub .lbl {
    width: 4.8em;
    font-weight: 400;
    font-size: 0.85rem;
  }

  .add {
    align-self: flex-start;
    color: var(--accent);
  }
</style>
