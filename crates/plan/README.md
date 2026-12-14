# camcraft-plan | Offline process options

The fork's three-stage planner lists the next setup, feature or tool choices
for a fixed-axis job. It reads a local JSON job and a policy. It runs
without a model, network or machine connection and produces no NC output.

## Try a synthetic job

Save this example as `demo.json` in the workspace root.

```json
{
  "source": "synthetic pilot and tap",
  "sides": [{"label":"top","axis":[0,0,1],"grip":"vise on base","setup_minutes":2}],
  "features": [
    {"label":"drill","axis":[0,0,1],"kind":"pilot","depth_mm":7,"center_mm":[0,0,1],"limits_mm":[4.99,5.01]},
    {"label":"thread","axis":[0,0,1],"kind":"tap","needs":[0],"center_mm":[0,0,0],"pilot_mm":[4.99,5.01]}
  ],
  "tools": [
    {"label":"small","family":"Drill","diameter_mm":5,"flute_mm":12},
    {"label":"large","family":"Drill","diameter_mm":9,"flute_mm":20},
    {"label":"tap","family":"Tap","diameter_mm":6}
  ],
  "trace": [{"side":0},{"feature":0},{"tool":0},{"feature":1},{"tool":2}]
}
```

Build with `cargo build -p camcraft-plan`. From the workspace root, use
the resulting binary in `target/debug` or put it on your path.

```
camcraft-plan crates/plan/rules.json demo.json options
camcraft-plan crates/plan/rules.json demo.json pick side:0
camcraft-plan crates/plan/rules.json demo.json why-not side:0
camcraft-plan crates/plan/rules.json demo.json best
camcraft-plan crates/plan/rules.json demo.json replay
```

Each invocation starts fresh. Supply the full sequence of picks, using
zero-based array indices. `pick` lists the options after those picks.
`why-not` explains the last argument without applying it. In this example
the first setup stays open because grip, assembly and size evidence is missing. `pick` carries the outstanding questions in `plan_checks`. The CLI prints
JSON on success and exits with an error for a refused pick.

## Describe the job

Give the job a nonempty `source`. Labels describe rows. Indices identify
them. The following checks use the supplied [rules.json](rules.json).

* **Sides** (1 to 256, at most eight million side/feature/tool cells). Give each side a unit direction `axis` and, if
  known, a `grip`. Use distinct rows for different grips. List indices in
  `jaws` for cuts the jaws cover, in `needs` for cuts required before
  loading, and in `loses_grip_after` for cuts that prevent any later
  loading of this side. A missing grip makes the selection unknown. A recorded grip still needs a physical check.
* **Features** (1 to 1024). Each row represents one removal. Its unit
  `axis` must face the same way as the selected side. All features in
  `needs` must be complete. For `tap`, `ream` and `bore`, include the completed pilot. The graph checks `center_mm` projected across the axis, the entry side and the pilot band against `pilot_mm`. Multiple possible pilot entry sides require confirmation. `other_axes` lists other possible directions for a piece.
  `depth_mm` is required reach, `corner_mm` limits cutter radius and
  `max_diameter_mm` limits cutter diameter. Negative `through_clearance_mm`
  indicates a cut past the protected floor. Zero is allowed. A known
  non-through cut uses `blind: true`. Report `no_inside_corner: true` only
  with positive evidence. Omission is unknown, including on outlines.
* **Tools** (1 to 4096). Each row identifies an assembly by index. Give
  its `family` and `diameter_mm`. Use separate rows for each `holder`.
  The policy maps feature kinds to families. Give both flute and stickout for axial reach. For a disc use neck and shoulder reach, stickout, thickness versus slot height and neck diameter versus neck space. Either a confirmed available assembly or a buyable one suffices. Unknown supply, width, holder, depth or clearance cannot certify fit.
* **Quotes** (optional). Provide at most one per `side`, `feature`, `tool`
  combination, with a nonempty `source`. Supply cycle `minutes` excluding
  changes, `load_pct` for display and signed assembly `clearance_mm` as
  available. Zero or negative assembly clearance blocks the tool.

A discrete plan still needs a physical check with the actual assembly and workholding.
The library's `verify` helpers operate on stock and materialized paths
separately from the options search.

## Read the result

Choices have three states. `confirmed` means a discrete finish exists under
the stated constraints. These choices appear first. `open` choices can be
picked and carry `to_check` items. Their descendants stay conditional.
`forbidden` choices have a rule violation or an exhausted search with no
continuation. They appear only under `blocked`. No status clears a machine.
`opens` and `closes` compare witnessed continuations, excluding conditional ones.
The older `best` search and footprint `compare` retain their strict semantics.
They report witnesses only, even when a conditional pick is available.

`expand` consumes an array of part views in mm (axis, top, bottom, stock_top,
outer, edge_count, stations). It returns possible work, including alternatives
for the outside wall. Choose the required operations and supply `needs`
indices before searching. Spotting after drilling the same station is blocked.

`next` reads a job and a separate object with `donors` (one sequence of
operation kinds per independent program) and `cuts` in observation order.
Supply the setup `side`, recorded `kind`, matched feature indices in
`pieces` and a tool index only when represented. Use `unlinked_setup` for
a group whose stock identity is unknown. It carries an explicit stock check
instead of crediting removal across that boundary. Use distinct `stock_group`
indices for independent work offsets. Set `center_cleared` on an interpolation
only with feed evidence of a complete centre-clearing orbit. It can establish
order, never pilot size or depth. A geometric association
is partial, so this replay can only find open choices, never confirm them.
It ranks kinds for the given side before testing the recorded sites and tool.
The default menu and rank use the most common next move. Each donor votes once
per kind following the last kind. The optional `similar_rank` diagnostic
prefers matches on the last two and set of prior kinds, then on the last
two, then the single-kind baseline. Ties use lexical order in both lists.
A missing association is unmatched, distinct from a rule against a choice.

Each loading counts toward `max_setups` and costs `setup_minutes`, including
the first. A feature pick reserves work at no cost. The tool pick completes
it and charges the quoted cycle plus `change_minutes` if the assembly index
changes from a previous one. Missing costs remain unknown.

`best` returns a finishing sequence if it found one. Only a fully priced,
exhaustive search certifies a minimum or an `equal time` tie. `priced_witness_minutes` is the cost of a known completion. `best_total_minutes` requires proof across every continuation.

`replay` reads the optional `trace` from the start. It records a blocked
choice and follows the observation to diagnose later steps. An invalid
stage or index stops replay. `trace_complete` reports whether the trace
removed every piece, even if a step was blocked.

## Read geometry and compare observations

Set `PREFLOOR_HOLE_RULES` to the shared shop JSON. The loader reads
`global_rules.sizing` (`hole-rules/1`). A synthetic caller can instead
embed that object as `shared` in its policy. Use explicit `limits_mm`
first, otherwise `nominal_mm` with a documented `general_mm` half-width.
Do not use `max_diameter_mm` for nominal hole sizes. That is a hard physical
width. The tool's `unit_mm` is the last recorded decimal place in mm.
Half that unit handles reading precision. It cannot widen the print limits.
An observed oversize without a print remains visible with the shared note.
It confers no legal fit.

`recognize` accepts a triangle array in mm in place of the job. It returns
CamCraft face groups and vertical and transverse drill candidates. Exact
STEP features and linked drawing facts enter the graph as independent job
rows. Alternative manufacturing methods are hypotheses. Resolve them before
asking for a finish, since the solver requires every supplied piece.

`compare observations.json` takes a separate array of objects with side,
pieces (indices touched by the cut), and tool (index or null). Populate
these by matching motion to an already frozen inventory. The comparison
uses the first supplied matching piece as representative and records only fully covered
observed pieces gone. It never extends the tool bank. A repeated pass can
match geometry even when the graph already removed that piece.
`ranked` returns the compact list, with confirmed picks first and then
descending TRAIN `uses` within each status. Ties retain index order.
Tool counts are keyed by role. Replay labels each prefix so that later
conditional matches cannot count as uninterrupted legal steps.


## Load and coverage evidence

Run `camcraft-plan RULES BODY loads` with millimetre `bounds` (low and high
XYZ), `source`, and a conservative `removals` box per indexed feature.
Use `"shape":"block"` only for a solid blank, naming its evidence in source.
Use `"shape":{"part":[{"face":1,"bounds":[[0,0,0],[20,0,10]]}]}`
with the full list of certified planar rectangles. A pad must be material
throughout. Never fill a trimmed face's voids with a bounding box.
The returned side rows include jaw and parallel exclusions and loss of
support on reloading. A clamping direction spans two opposed flats.
Both seats must fit on the underside. This conservative version requires
each contact rectangle on one face. Partial, offset and soft jaws need
separate evidence. The parallel set in the default policy is unconfirmed.
All resulting loads need review until the supplied policy records verified
hardware. At or above the configured height over grip ratio, require review.

Use the returned side as a unit with its jaw exclusions. A text grip or
holder is only a label. A holder requires a nonempty source and sections
of positive [height, lower diameter, upper diameter] in mm. Verify assembly
clearance separately for each combination. The shared hole policy must
supply consistent axis-line epsilons in both units.

Run `camcraft-plan RULES WORK coverage` on an array of work-frame records.
Each contains cutter radius, flute, tolerance, disjoint feed segments
`feeds` as XYZ endpoint pairs, and the required `pieces` as detailed in
[src/coverage.rs](src/coverage.rs). Supply flat-tool feed on planar
floors, straight wall strips or one axial stroke per cycle station. Pre-group
passes of the same work before replay. Preserve discontinuities between
feeds. A high pass below stock top counts as contact. It cannot complete a
floor. Direct wall segments so the outward normal points to the left
in the work XY plane. A feed may run in either direction on that side.
Include all required floor and wall patches for a compound removal.
The check measures geometric coverage, not compliance with a print or
safety of a machine operation. Curved walls and changing tool axes are
outside this proof.

A `compare` observation can include the same single work record under
`footprint`. Observations without it are contact evidence only. `covered`
is the strict count. Each hole and each station must match. Partial work
does not mark a feature gone or extend the legal prefix. With
`PLAN_PROFILE` set, `recognize` writes individual facet grouping and
drill recognition timings to stderr.

## Comparing observed work

For each feature, optional `programs_by_tool` gives one distinct-program
count per assembly in inventory order. Build it on different parts.
Omit it to use kind frequencies. Supply each tool's overall program count
in `uses.all` to compare both orders on the identical menu. In the replay
`rank` follows the feature evidence and `global_rank` the overall count.
Break equal counts in inventory order. Neither rank makes a choice legal.
Check `open`, `legal_prefix`, coverage, and any missing setup or tool facts.

Run `camcraft-plan RULES INPUT recesses` in an orthogonal work frame (mm).
Supply `planes` from planar faces perpendicular to the work axis. Each has a
unique numeric `face`, `z`, outward direction flag `up`, and projected XY
`triangles` of its actual trim. Supply all such faces together. Upward and
downward patches must overlap in projection. Intervening planar material is
subtracted. Use the result as possible side work even when a general face
classifier named each plane an exterior face.

Optional `discs` have radius, axial thickness and disjoint tool-bottom feed
segments as XYZ endpoint pairs. The returned zero-based `feed_indices`
identify entries with a level disc sweep overlapping the projected gap within
its height. Do not bridge rapids. This is contact evidence only. Tessellation,
interior obstructions, radial entry, neck, grip and the finished area still
need separate evidence. An enclosed void may have a pair as well.

## Profile associations and facing

For a facing feature, `depth_mm` is material above the target plane in
the selected setup. Leave it absent when stock is unknown. A measured
zero blocks the face even if the part recognizer found a support plane.

The `profiles` command takes a JSON array of feeds, vertical walls, cutter
radius, signed wall allowance, flute length and association tolerance in
millimetres. Orient each straight wall with its free side on the left.
Supply cylinder centres in XY and indicate an internal surface with
`internal: true`. Check returned witness points against the bounded native
face before associating the operation. A match can identify a rough pass.
It never counts as full footprint evidence or changes `coverage`.

## Concrete move menus

For one stock group and one side, use the zero-based feature indices
in each `next` row's `available` field. Collapse alternative methods
on a physical site under a stable ID. Pass an array to
`camcraft-plan RULES INPUT moves`. Each item contains

- `features` with `id`, `size` (dimension signature including termination),
  alternative `kinds`, optional single-bore `diameter_mm` and optional
  `wall` ID for the edge. Include completed supporting walls with no
  kinds. Keep distinct work requirements separate in the size signature.
- `prior` in order, with `sites`, `kind`, `pass` (rough, finish, prepare,
  partial or unknown), optional signed `left_mm` and optional `drill_mm`.
  Supply only observed earlier actions for this load and side. A partial
  contact is not a finish. A drilled opening can still require a thread.
- Each feature may declare `requires` from its actual route (`spot_if_used`,
  `pilot`, `hole`, `wall`, `rough`). These are prerequisites, never inferred
  from future operations. A missing required predecessor removes the move.
  Without a required method a single operation can rough and finish, a
  cone can prepare an entry, or the previous setup can have cut the edge.
  The rule table then attaches checks to the move. A recorded drill
  establishes an order event only. The graph still checks pilot axis,
  side and size.
- Optional `stock` contains the registered prefix below. Match a probe to
  a feature by ID, `xy_mm` and final diameter. A confirmed full through
  disk removes that station before grouping. Keep threading or other
  outstanding requirements distinct from a pilot diameter.
- `spot_required` is the old retrospective label. Only `audit-moves` reads
  it. Never send audit output to the picker. The list from `next` is
  preliminary work kinds, not the concrete move menu.

The command `moves` groups equal sites with matching states, requirements
and alternatives. Empty groups disappear. Each group includes the latest
associated action and simulation readings by site if available. The
after field describes intent. Check stock, grip, reach, tool and drawing
requirements separately. No planning move authorizes machining.

## Inspecting stock

`camcraft-plan RULES INPUT remaining` reads one stock group in mm.
Provide XYZ `low` and `high`, optional cylinder axis (0, 1 or 2), `cell`
pitch, `probes` with `id`, `xy` and optional final `through_mm` diameter,
and `operations` in order. Each operation has `axis` [0,0,1], `radius`,
`ball` flag, optional `corner` radius or `cone` cotangent and `segments`,
each a pair of world XYZ feed endpoints. Cone endpoints are virtual tips.
Supply only complete registered posted motion for a planning decision.
Stop on unsupported geometry, offsets, motion or tool definitions.
Native trajectory diagnostics do not qualify.

The initial snapshot and one per operation report centre-cell heights,
not face coverage. Null can mean air or an unmeasured point. A separate
CamCraft sure cut bounds residual height over the full final disk from
above, starting from the enclosing box. Only that upper bound at or below
the stock bottom establishes breakthrough. False means unconfirmed.
Neither a sampled centre nor a diameter in a tool record can close a hole.

## Compare the last stock state

Run `camcraft-plan RULES JOB compare-stock REFERENCE` with a JSON job containing
a `prefix` (the box version of the remaining-stock input above) and a nullable
`tolerance_mm`. The reference is a binary STL in mm. Register the stock, mesh
and motion in the same upright setup frame before calling. Use the stock
comparison limit from the source, never a mesh simplification parameter.

Station zero is the blank. Later stations include sampled heights, counts of
lowered columns and sampled volume change. The last grid is compared against
the top projection of all reference triangles. Heights below the stock bottom
are clipped to the bottom for this difference. Empty reference columns are
counted as air. The result records the maximum gap, a witness, mean absolute
gap, reference heights at the probes and the largest excursion of any
reference vertex past the box. A missing limit gives a null verdict.
An out-of-box excursion beyond the supplied limit also fails the comparison.
Agreement only covers the sampled top grid. It cannot establish unseen
pocket walls, voids, gouge clearance, or zero removal between samples.

## Diagnose a side fixture against the carried stock

Use the offline `contact-probe` binary with a single JSON object on stdin.
The result is diagnostic only. It cannot authorize a post. Use the
checked job and the normal whole-fixture verification for that.

Supply millimetres in the native program frame. `lo` and `hi` are XYZ
corners of the initial box. `incoming_radius` is the first cutting radius
in the new setup. `stages` are the previous setups in order and the new
setup with no cuts. Each has a relative signed quarter-turn `matrix`
(three rows), `offset` (XYZ), and `cuts`. The first transform must be the
identity. Never pass absolute transforms as relative ones.

Each cut carries `kind` (square `end_mill` or `drill`), `radius`, the
included `drill_deg` when drilling, and the native `moves` in that setup.
Use only straight or XY arc motions with vertical axes. Reject unsupported
tool profiles, missing operations or stale caches before sending the job.
No other shapes or partial jobs are represented by this interface.

In the final frame, `points` holds XY queries and `boxes` holds pairs
of XYZ corners of rectangular supports. Query both rails and both pads
separately. The point response gives the actual column centre, the grid
intervals, continuous sweep intervals and any ray error. The region
response only reports empty if CamCraft classifies the entire box empty,
possibly in tiles. Material includes a witness box. Mixed or unread
regions still need investigation. A sample never overrules a region.
The measurement does not check force, reach or contact stability.
