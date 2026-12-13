<script lang="ts">
  // A sound's waveform (0.10.0), drawn from the peaks the server sends:
  // mirrored bars about a center line, as most audio apps draw them. It
  // stretches to whatever box it is given (the Sounds card's rows, the
  // picker's tiles, the vocoder's roles). With no peaks yet (still being
  // asked for), a flat line.

  let { peaks, bars = 120 }: { peaks: number[] | undefined; bars?: number } = $props();

  const W = 240;
  const H = 40;

  /** One path of bars: each takes the loudest peak in its stretch. */
  const d = $derived.by(() => {
    const p = peaks ?? [];
    const n = Math.max(1, bars);
    const step = W / n;
    let out = '';
    for (let i = 0; i < n; i++) {
      let v = 0;
      const a = Math.floor((i * p.length) / n);
      const b = Math.max(a + 1, Math.floor(((i + 1) * p.length) / n));
      for (let k = a; k < b && k < p.length; k++) v = Math.max(v, p[k]);
      const y = Math.max(1, (v / 32767) * (H / 2 - 1));
      const x = i * step;
      out += `M${x.toFixed(1)} ${(H / 2 - y).toFixed(1)}h${(step * 0.6).toFixed(1)}v${(2 * y).toFixed(1)}h-${(step * 0.6).toFixed(1)}z`;
    }
    return out;
  });
</script>

<svg class="waveform" viewBox="0 0 {W} {H}" preserveAspectRatio="none" aria-hidden="true">
  <path {d} />
</svg>

<style>
  .waveform {
    display: block;
    width: 100%;
    height: 100%;
  }

  path {
    fill: var(--accent);
    opacity: 0.85;
  }
</style>
