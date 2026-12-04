# The 2D view's look: grid and legend

Status: decided in part (grid, legend); nothing built · Front: U · Touches: render (the grid's lines and tick labels, `meshes/axes.rs` and `frame.rs`; the legend's draw items), app (painting the legend panel; the mono font), typeset (the legend's formulas, once `display.md`'s crate exists)
Dates: discussed and decided 2026-12-04

The 2D view looked "very uniform and borderline unusable" (the user, 2026-12-04): the
lines at ±5 were as bright as the axes, every grid line had one weight, there were three
tiny tick numbers on the bottom edge, curves were thin, and the hover readout and the
curves' names were separate small texts. The options were mocked up on a design canvas
(https://claude.ai/artifact/QBaYz6SX4MdQnWJwcSvYoR), each on the same scene (2 sin x,
x²/4, tan x, the contour x² + y² = 25).

## Decisions (2026-12-04, the user's, from the canvas)

1. **The grid is grey graph paper, three levels** (picked from eight graph-paper
   variants, then eight variants of grey; "grey, as picked" on the canvas). On the view's
   dark background (#151617), white lines at:
   - every 0.2 units: 4% opacity, 1 px;
   - every 1 unit: 9%, 1 px;
   - every 5 units: 19%, 1 px;
   - the axes: 60%, 1.5 px.
   No tint. (Offered: blue, green, blueprint, amber, light paper; and on grey: softer,
   stronger, dotted fine lines, two levels, halves, thick majors, charcoal.) The steps
   0.2 / 1 / 5 are for this zoom; as the view zooms, they scale with the tick spacing
   (`nice_spacing`, 1-2-5) the view already uses, so the three levels keep their ratio.
2. **The legend is a panel in the top-right corner, with the values at the cursor**: the
   legend and the hover readout become one panel. A header line `x = 1.60`, then one row
   per plot: a short line in its color, its formula, its value at the cursor
   right-aligned (`—` for an equation, which has no one y there). (Offered: a panel
   without values, top-left; labels beside the curves.)
3. **The legend's formulas are typeset, in the editor's mono font**: italic variables,
   upright `sin` and `tan`, real superscripts, a stacked fraction for `x^2/4`, `sin x`
   without parentheses, but set in JetBrains Mono, not STIX Two ("I like the fact that
   they are typeset better but I like the actual font of the plain panels better").
   (Offered: plain text as typed; typeset in STIX Two; typeset in Inter.)

## Still open (mocked up, not chosen)

- Curve width: the mockups draw 2.5 px (today ~1.3).
- Tick numbers: at every whole number along the axes with a halo (the mockups), or kept
  at the edges.
- Contours: filled bands with labelled index lines every 10 and a colorbar (board D), or
  today's lines.
- Focus on hover (board C): the hovered curve brighter and wider, its zeros, extrema and
  intersections marked.

## The design (to refine when building)

- **Grid.** One mesh per level, drawn back to front (fine, unit, major, axes) so the
  brighter lines are never covered; opacities are constants beside the existing grid
  code. Lines that coincide with a higher level are drawn only at the higher one.
- **Legend.** Built in `render` as data (rows: color, formula, value), painted by the
  app. The formula is a plot's display text; typesetting it needs `display.md`'s
  `typeset` crate (round 7), laid out with the mono font's metrics. Until then the panel
  can ship with plain text, the same rows. A plot with no value at the cursor shows `—`.
- **Font.** JetBrains Mono (SIL Open Font License) bundled for the legend, as STIX Two
  is for the display column; its italic is used for variables.

## Later

A light theme (light paper was offered and set aside); a polar grid for polar plots.
