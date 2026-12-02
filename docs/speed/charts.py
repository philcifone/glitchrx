#!/usr/bin/env python3
"""Draw the speed report's charts from the saved benchmark runs.

    python3 docs/speed/charts.py

Reads runs/1-baseline.md, runs/2-threads.md and runs/3-final.md (the output
of crates/glitchrx-core/tests/speed.rs) and writes plain SVG files to
charts/. No libraries: the charts are simple horizontal bars, and an SVG
written by hand shows the same in a browser, on GitHub and in an editor's
Markdown preview, light or dark (the colors follow prefers-color-scheme).
"""

import re
from pathlib import Path

HERE = Path(__file__).parent
RUNS = HERE / "runs"
OUT = HERE / "charts"

# Two categorical colors, checked for color blindness and contrast on both
# surfaces (light, then dark). "Before" is slot 1, "after" slot 2.
STYLE = """
  .surface { fill: #fcfcfb; }
  .ink { fill: #0b0b0b; }
  .ink2 { fill: #52514e; }
  .grid { stroke: #e4e3df; stroke-width: 1; }
  .s1 { fill: #2a78d6; }
  .s2 { fill: #eb6834; }
  @media (prefers-color-scheme: dark) {
    .surface { fill: #1a1a19; }
    .ink { fill: #f0efec; }
    .ink2 { fill: #c3c2b7; }
    .grid { stroke: #34332f; }
    .s1 { fill: #3987e5; }
    .s2 { fill: #d95926; }
  }
  text { font-family: system-ui, -apple-system, "Segoe UI", sans-serif; }
"""


def ms(text):
    """'8.14 s' or '603 ms' (perhaps in **bold**) as milliseconds."""
    text = text.strip().strip("*")
    value, unit = text.split()
    return float(value) * (1000 if unit == "s" else 1)


def label(v):
    """Milliseconds as the benchmark writes them."""
    if v >= 1000:
        return f"{v / 1000:.2f} s"
    if v >= 10:
        return f"{v:.0f} ms"
    return f"{v:.1f} ms"


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def read(name):
    """One run: every effect's times, and every setlist jam by jam."""
    lines = (RUNS / name).read_text().splitlines()
    effects, setlists, current = {}, {}, None
    section = None
    for line in lines:
        if line.startswith("## "):
            section = line[3]
        elif section == "1" and line.startswith("| ") and not line.startswith("| Effect"):
            c = cells(line)
            if len(c) == 6 and c[2][0].isdigit():
                effects[c[0]] = {"full": ms(c[2]), "rgb": None if c[5] == "same" else ms(c[5])}
        elif line.startswith("**"):
            current = re.match(r"\*\*(.+?)\*\*", line).group(1)
            setlists[current] = {"jams": [], "total": None}
        elif current and line.startswith("| "):
            c = cells(line)
            if c[1] == "**All jams**":
                setlists[current]["total"] = (ms(c[2]), ms(c[3]))
            elif c[0].isdigit():
                setlists[current]["jams"].append((c[1], ms(c[2]), ms(c[3])))
    return effects, setlists


def bar(x, y, w, h, cls, tip):
    """A bar from the baseline at `x`, its far end rounded (4 px)."""
    r = min(4, w / 2, h / 2)
    if w <= 0.5:
        return ""
    return (
        f'<path class="{cls}" d="M{x:.1f},{y:.1f} h{w - r:.1f} '
        f"a{r},{r} 0 0 1 {r},{r} v{h - 2 * r:.1f} a{r},{r} 0 0 1 -{r},{r} "
        f'h-{w - r:.1f} z"><title>{tip}</title></path>'
    )


def ticks(top):
    """Round gridline values up to `top`."""
    for step in [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000]:
        if top / step <= 5:
            return [step * k for k in range(0, int(top // step) + 1)]
    return [0, top]


def chart(path, rows, series, note=""):
    """Horizontal bars: `rows` is [(label, [value per series])], values in
    ms; `series` names the bars of each row (one name: no legend)."""
    width, left, right = 760, 190, 80
    bar_h, gap, group_gap = 11, 2, 12
    per_row = len(series) * bar_h + (len(series) - 1) * gap
    top = 46 if len(series) > 1 else 18
    plot_h = len(rows) * (per_row + group_gap)
    height = top + plot_h + 36 + (16 if note else 0)
    most = max(v for _, vs in rows for v in vs if v is not None)
    grid = ticks(most)
    scale = (width - left - right) / max(grid[-1], most)
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" '
        f'width="{width}" height="{height}" role="img">',
        f"<style>{STYLE}</style>",
        f'<rect class="surface" width="{width}" height="{height}" rx="10"/>',
    ]
    if len(series) > 1:
        x = left
        for k, name in enumerate(series):
            out.append(f'<rect class="s{k + 1}" x="{x}" y="16" width="12" height="12" rx="3"/>')
            out.append(f'<text class="ink2" x="{x + 18}" y="26" font-size="13">{name}</text>')
            x += 28 + 8 * len(name)
    for g in grid:
        gx = left + g * scale
        out.append(f'<line class="grid" x1="{gx:.1f}" x2="{gx:.1f}" y1="{top - 6}" y2="{top + plot_h}"/>')
        out.append(
            f'<text class="ink2" x="{gx:.1f}" y="{top + plot_h + 18}" font-size="11" '
            f'text-anchor="middle">{label(g) if g else "0"}</text>'
        )
    y = top
    for name, values in rows:
        out.append(
            f'<text class="ink" x="{left - 10}" y="{y + per_row / 2 + 4:.1f}" font-size="13" '
            f'text-anchor="end">{name}</text>'
        )
        for k, v in enumerate(values):
            if v is not None:
                w = v * scale
                tip = f"{name}, {series[k]}: {label(v)}"
                out.append(bar(left, y, w, bar_h, f"s{k + 1}", tip))
                out.append(
                    f'<text class="ink2" x="{left + w + 6:.1f}" y="{y + bar_h - 1.5:.1f}" '
                    f'font-size="11">{label(v)}</text>'
                )
            y += bar_h + gap
        y += group_gap - gap
    if note:
        out.append(f'<text class="ink2" x="{left}" y="{height - 12}" font-size="11">{note}</text>')
    out.append("</svg>")
    (OUT / path).write_text("\n".join(out) + "\n")
    print("wrote", OUT / path)


def main():
    OUT.mkdir(exist_ok=True)
    base_fx, base_sets = read("1-baseline.md")
    mid_fx, mid_sets = read("2-threads.md")
    final_fx, final_sets = read("3-final.md")

    # The headline: the 12-jam setlist, export, at each stage.
    stages = [
        ("Before", base_sets["12 jams"]["total"][0]),
        ("Oscillator table, threads", mid_sets["12 jams"]["total"][0]),
        ("Channels, kept masks", final_sets["12 jams"]["total"][0]),
    ]
    chart("progress.svg", [(n, [v]) for n, v in stages], ["Export at 24 MP"])

    # Every effect that took 200 ms or more at Full before.
    rows = [
        (e, [base_fx[e]["full"], final_fx[e]["full"]])
        for e in sorted(base_fx, key=lambda e: -base_fx[e]["full"])
        if base_fx[e]["full"] >= 200
    ]
    chart(
        "effects.svg",
        rows,
        ["Before", "After"],
        "Mono, defaults, 6000 x 4000. Invert's default mode; its lightness mode is in the setlist chart.",
    )

    # RGB: the same effects with three channels.
    rows = [
        (e, [base_fx[e]["rgb"], final_fx[e]["rgb"]])
        for e in sorted(base_fx, key=lambda e: -base_fx[e]["full"])
        if base_fx[e]["full"] >= 500 and base_fx[e]["rgb"] is not None
    ]
    chart("effects-rgb.svg", rows, ["Before", "After"], "RGB (channels = 3), defaults, 6000 x 4000.")

    # The 12-jam setlist, jam by jam.
    before = base_sets["12 jams"]["jams"]
    after = final_sets["12 jams"]["jams"]
    rows = [(f"{i + 1}. {b[0]}", [b[1], a[1]]) for i, (b, a) in enumerate(zip(before, after))]
    chart(
        "twelve.svg",
        rows,
        ["Before", "After"],
        "Export, 6000 x 4000, RGB. The masked jam is timed from its second render.",
    )

    # Every setlist: the export.
    names = ["12 jams"] + [n for n in base_sets if n != "12 jams"]
    shown = {"12 jams": "benchmark (12 jams)"}
    rows = [
        (shown.get(n, n.replace("/1.setlist.toml", "").replace("/2.setlist.toml", " (2)")),
         [base_sets[n]["total"][0], final_sets[n]["total"][0]])
        for n in names
        if n in final_sets
    ]
    chart("setlists.svg", rows, ["Before", "After"], "Whole setlist, export, at each setlist's own work size.")


if __name__ == "__main__":
    main()
