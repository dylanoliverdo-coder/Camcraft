## #3753 - Rest rings and Zigzag closing rings: pin first, then three slices

**What was decided.** The work of #3753 goes to `side/path-kernel` in
three slices:

1. Pins (this PR). Two tests in the `machining2d` suite of
   `camcraft-motion` record the old planner's output on side/path-kernel
   47e1bd173, as golden CL files:
   - `rest_rings_unchanged_by_the_shared_planner`: the rest pocket with
     Waterline (climb and conventional), Auto and Offset rings, and the
     rest pocket with a "Do not touch" zone. This reaches
     `rest_rings::rest_passes` through its two callers in
     `pocket_avoid_level.rs`.
   - `zigzag_closing_ring_unchanged`: the Zigzag pocket with an island
     (climb and conventional), the Zigzag rest pocket and the Zigzag
     pocket with a "Do not touch" zone. This reaches
     `pocket_zigzag::rest_passes` through each of its callers.
   No production code changes.
2. Rest machining on the kernel: the rest area becomes one input of the
   shared ring set. The old route keeps its output (pin 1 stays green).
3. Zigzag on the kernel: the closing ring is ring k = 0 of the shared
   ring set. The old route keeps its output (pin 2 stays green).

**Why.** The issue asks for "identical output". A pin recorded before any
code change is the only proof of that. The two old functions share one
name and one caller (`pocket_avoid_level.rs`), and one PR for the two
changes would touch that caller two times. Small slices keep the review
under the safety floor short.

**Dropped.** One PR for all of #3753: too large for one review, and the
pins would be recorded on a head that already holds the change. App-level
NC pins: the app goldens of the Zigzag pocket already exist
(`pocket_zigzag_plate_with_island.nc`), and the motion CL is the layer
that the slices change.

**Cost to change later.** Low. The goldens are recorded again with
`WRITE_GOLDEN=1`; a moved reading needs old -> new and its cause in the
PR body.

**Port to main (2026-12-22).** Slice 1, the pins only, lands on `main`
at 26a7f36a9ffd19debca4825e3d3c0efbd10c4f6d. Slices 2 and 3 are not this
port: rest machining on the V2 kernel is #7795. The original Done means
of #3753 (no ring or chain code left in `rest_rings.rs`) is not met by
the pins, so the issue stays open. The commit and the PR use `Refs #3753`.

**Readings moved, and why.** `rest_rings.rs` and `pocket_zigzag.rs` are
unchanged since the recording on side/path-kernel 47e1bd173 (commit
77908bc2fe). Three Zigzag goldens that are not rest passes still match
those bytes: `zigzag_closing_island_climb.cl` (280 moves),
`zigzag_closing_island_conventional.cl` (280) and
`zigzag_closing_avoid_climb.cl` (326). The six rest goldens do not.
Main has since landed #2032: a rest plunge stands only where the whole
cutter disc is proved clear of the stock the previous cut left, then
feeds in a straight line into the rest (55842677f6), and an open pass
whose start is hidden is fed at a later vertex and walks back
(18cd278a40). Each rest golden's first rapid moves in from the corner,
and the move count grows by that approach. Re-recorded with
`WRITE_GOLDEN=1` on this main. Old move count, then new:

- `rest_rings_waterline_climb.cl`: 49, then 55
- `rest_rings_waterline_conventional.cl`: 49, then 55
- `rest_rings_auto_climb.cl`: 49, then 55
- `rest_rings_offset_rings_climb.cl`: 94, then 112
- `rest_rings_avoid_waterline_climb.cl`: 38, then 42
- `zigzag_closing_rest_climb.cl`: 521, then 535

## #3753 - One chain law for the old 2D planner (2026-12-27)

**What was decided.** The copies of the ring and chain code of the old
planner become one module, `crates/motion/src/machining2d/ring_chain.rs`:
the ring family, the interior-out order, the chain law with its sweep, and
the travel direction of a loop. `waterscan.rs` (Waterline), `rest_rings.rs`
(rest rings) and `pocket_zigzag.rs` (closing rings) call it. The old text
of the issue names `ring_set` and `ring_links`; no `ring_set` module exists
on `main`, and `ring_links` holds the links of the 2D Offset, not this law.
The Zigzag function `rest_passes` is now `closed_zigzag_passes`, so no two
functions share that name.

**Kept as it was, on purpose.** The output does not change, thus three
differences of the callers stay in the callers:

- Waterline refuses a plan past the pass budget before the first ring
  (#6069). The rest rings do not have this refusal.
- Waterline skips a pair of rings in two parts of the area (#7121). The
  rest rings give no parts, so each pair gets the full chord test.
- The rest rings drop a point that is equal to the point before it.

**What stays in `pocket_zigzag.rs`.** The rows, and the seam law of the
rotary wrap (#3168). That law has no second copy.

**Dropped.** The pass budget and the parts for the rest rings: each can
change a refusal or the time of a plan, and this change is without a change
of behaviour. A move of the rest rings to the path kernel: that is #7795.

**Cost to change later.** Low: one module and three callers.
