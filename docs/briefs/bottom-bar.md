# Brief: the bottom bar opens

Size: feature. Options round, waiting for a pick:
`docs/options/2026-12-23-bottom-bar.html` (it also says what the engine
measures today, and what measuring more would cost).

**Problem.** A slow setlist does not say which jam makes it slow, and "too
heavy live" does not say why. On a phone, a crop or a smaller work size
leaves the file name no room in the closed bar.

**Moment of use.** Mid-edit, when a render drags or stops: which jam is it,
and what ran this time?

**Done looks like.** One tap on the bar shows how long the last render took,
each jam's share, and what was kept from before. The closed bar on a phone
always shows enough of the name to tell files apart.

**Must keep.** The photo does not move, and the jams and the add tab stay as
they were under the bar. Errors and notices still take the bar's place. The
desktop bar's facts. Only measured numbers.

**Out of scope.** Editing metadata. Dragging the bar. Tuning effects for speed.

**Settled.** How it opens, moves and looks: photoRx's editor bar (its SPEC,
"The bar opens"), opened by the chevron, a tap on the bar, or I, which is
free here. Escape closes it.

**Reversible?** Yes: screen only, plus a header on the preview's answer. No
file or setting changes.

## States to cover

- No photo; no jams; one jam; more jams than fit (the list scrolls).
- Some jams kept from before; a remembered picture; jams switched off.
- Too heavy, live (3 s) and exact (30 s).
- Groups (the blend counts in the group's last jam) and a smush (one row).
- Zoomed in: the times are those of the sharp patch's render.
- An error or notice while it is open; full view and cropping close it.
- Keyboard focus follows the chevron; reduced motion.
