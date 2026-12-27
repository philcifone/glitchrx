<!-- RX-UI: the working line, a near copy of photoRx's. -->
<!-- The working line: while glitchRx is busy with something you are
     waiting for (lib/work.svelte.ts), a short green segment glides along
     the stage's top edge, just under the top bar, and stays there in full
     view. One signal for the whole app; it never covers the photo. Nothing
     shows for the first 200 ms, and once shown it stays at least 400 ms.
     With reduced motion it stands still, at part strength, in the middle.
     Copied from photoRx 0.14.0 (its D-80, WorkingLine.svelte), placed on
     the stage rather than fixed under the bar, since glitchRx's bar slides
     away in full view. It replaces the line that showed at once. -->
<script lang="ts">
  import { work } from '../lib/work.svelte';
</script>

<div class="line" class:on={work.shown} role="status" aria-live="polite">
  <span class="visually-hidden">{work.shown ? 'Working' : ''}</span>
  <span class="seg" aria-hidden="true"></span>
</div>

<style>
  .line {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 2px;
    z-index: 3; /* over the photo and the mask painter */
    overflow: hidden;
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.2s ease;
  }

  .line.on {
    opacity: 1;
  }

  .seg {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 22%;
    border-radius: 1px;
    background: var(--accent);
    animation: glide 1.4s cubic-bezier(0.45, 0, 0.55, 1) infinite;
    animation-play-state: paused;
  }

  .on .seg {
    animation-play-state: running;
  }

  /* From off the left edge to off the right (100 / 22 of its own width). A
     transform, not `left`: it keeps gliding while the page itself is held up. */
  @keyframes glide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(455%);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .seg {
      animation: none;
      left: 39%;
      opacity: 0.6;
    }
  }

  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
