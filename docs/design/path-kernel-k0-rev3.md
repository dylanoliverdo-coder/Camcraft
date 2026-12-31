# Path kernel K0, revision 3: one core engine, four base strategies, five new stages

Provenance: our own design notes for `camcraft-pathkernel`; geometry from the public literature in section 12 (shortest paths among obstacles, involutes of a circle, fast marching, medial axis and cut locus, spiral and trochoidal pocket milling, biarc fitting, RS-274 / ISO 6983 arcs); no HSMWorks code, text, UI strings, parameter names or output inspection.

Issue: #4895 (umbrella #4023). Status: design only. No code, no test, no
dependency and no change of the default planner come with this document.

## 0. How to read this document

- The K0 record is `## #4024 - Path kernel K0: ...` in `RECOMMENDED.md`
  (revision 2 and its revision notes). The record `## #4325 - Path kernel
  delivery` in `RECOMMENDED.md` replaced its delivery parts. This document
  is revision 3. Read it next to those two records.
- This document replaces only the parts that section 11 names. All other
  parts of the K0 record stay in force: the stage types, the laws L1 to L7,
  the link rule, the Prime Directive section, and "What phase 1 keeps open".
- The source of each number is the body of #4895 (the 19 decisions of the
  maintainer), the comment "Pass criteria" on #4895, and the two
  `Maintainer:` comments on #4895 (the revised text, and control 4). Where
  a number is not in those texts, the design takes a recorded decision
  (section 13 lists each question and the file of its decision).
- The decisions that this document takes are in `docs/decisions/4895-*.md`.
- Words: "S" is the entry point (the helix centre). "Step" is the stepover
  (the load, 1.6 mm in the controls). "Clearing region" is the area that
  the tool centre can reach during clearing: the pocket minus the tool
  radius and the stock to leave. "Leave" is the stock to leave.

## 1. Purpose and scope

### 1.1 Purpose

The path kernel is one core engine. It holds four base strategies. An
operation type does not carry its own planner. It sets the parameters of
a base strategy ("it mutates the strategy"). The maintainer's words of
2026-12-16 are in the body of #4895.

The old 2D Adaptive planner (`crates/motion/src/machining2d/adaptive/`) is
replaced by the kernel. The kernel does not wrap it. This replaces the
part of revision 2 that kept the HSM planner behind the load trait
(section 11).

### 1.2 Milestone 1 (decision 1)

| Operation | In milestone 1 | Default base strategy |
|---|---|---|
| 2D Adaptive, method Spiral | yes | morphing spiral |
| 2D Adaptive, method Trochoidal | yes | edge-walking fronts |
| 2D Pocket, strategy Adaptive | yes | morphing spiral |
| 2D Pocket, strategy Waterline | yes | offset rings |
| 2D Pocket, strategy Offset rings | yes | offset rings |
| 2D Pocket, strategy Zigzag | yes | zigzag rows |
| 2D Pocket, strategy Auto | yes | the strategy that `PocketStrategy::resolve` selects today, named in a note |
| 2D Contour | yes | the finish stage only (one wall lap for each level) |
| 2D Offset | yes | offset rings |

- Islands are in milestone 1.
- Several depth levels are in milestone 1. The level ladder stays outside
  the kernel, as in revision 2. It calls the kernel one time for each level.
- Each level gets its own helix in the cleared column of the level above.
  The step down is that of the operation (Q12,
  [`4895-depth-levels-entry.md`](../decisions/4895-depth-levels-entry.md)).

### 1.3 What does not change

- The default planner stays old. The switch is `CAMCRAFT_PLANNER`
  (`crates/pathkernel/src/engine.rs:10`; values `old`, `new`, `kernel`). A
  per-operation setting name comes with #4878. The Settings control comes
  with #7382.
- The old planner stays behind the switch until the four controls pass as
  law tests (decision 4). Then a removal PR follows.
- The old defects #7374, #7375 and #7376 are not fixed in the old planner.
  They close as "fixed by the core". #7377 stays `P1` (decision 4).
- Each path that the kernel plans is marked "experimental". Posting stays
  refused until the switch PR of its kind (**Path kernel on main**).
- No default changes in any PR of this plan. The switch is a separate PR,
  on the word of the maintainer.

### 1.4 Later kinds (decision 19)

The seed table `KindInfo::ALL` (`crates/app/src/operation/kinds.rs`) has
52 kinds today. Phase 1 (`PHASE1_KINDS`,
`crates/app/src/operation/planner_switch.rs:17-34`) has 16 kinds. Thus 36
kinds are outside phase 1. Decision 19 says 33: three kinds came after
revision 2 (Rotary Guided, Center Punch, Laser Profile). The list has all
36 (Q11, [`4895-later-kinds-count.md`](../decisions/4895-later-kinds-count.md)).

Milestone 1 takes 4 of the 16 phase-1 kinds. The other 12 phase-1 kinds
and the 36 other kinds are later milestones. The tables give, for each
kind, the base strategy that it would use and the stage that it needs.
"Not a base strategy" means that the kind has no clearing path: it uses
the K0 stages (a trace guide, a cycle) with no base strategy.

Phase 1, later milestones (12 kinds):

| Kind | Base strategy | Needs | Issue |
|---|---|---|---|
| Face | zigzag rows | rows over the stock top; air entry | #4885 |
| Circular | morphing spiral (R(phi) constant) | the milestone a stages | #4888 |
| Bore | morphing spiral (R(phi) constant) | the milestone a stages | #4889 |
| Thread | not a base strategy: a helix guide with a depth for each point | the exact helix of the entry stage (4.4) | #4890 |
| Trace | offset rings, one ring at offset 0 on the line | the trace guide of K0 | #4891 |
| Engrave | offset rings, one ring at offset 0 on the line | the trace guide of K0 | #4892 |
| 2D Chamfer | offset rings, one ring for each pass | the finish stage leads | #4893 |
| V-Carve | edge-walking fronts: the depth comes from the distance to the wall; the cut locus is the centre line | the distance field with the wall as the source (not a point) | #4894 |
| Slot | zigzag rows (one serpentine pass) | the milestone c stages | #4896 |
| Trochoidal slot | edge-walking fronts along the slot | the distance field and the hairpin stage | #4897 |
| Slot Undercut | offset rings, one ring at the undercut depth | the trace guide of K0 | #4898 |
| 3D Pocket | for each level, the 2D strategy of that level | all four strategies on a level slice | #4887 |

Outside phase 1 (36 kinds). The phases are those of the K0 roadmap, and
the three new kinds join the phase of their family.

| Kind | Phase | Base strategy | Needs |
|---|---|---|---|
| Plasma Profile, Waterjet Profile, Laser Profile | 2 | offset rings, one ring with the kerf | the sheet guide, pierce entry (#4907 to #4914) |
| Center Punch | 2 | not a base strategy: point sites | a cycle plan step (#4947) |
| Drill | 2 | not a base strategy: point sites | a cycle plan step (#4947 to #4949, #4951) |
| Probe | 2 | not a base strategy: point sites | a cycle plan step (#4950) |
| Facing, Profile Rough, Groove Rough, Multi-Pass Turning | 3 | zigzag rows in the Z-X plane | the lathe plane, the insert shape (#4934 to #4945) |
| Profile Finish, Form Turning, Groove Finish, Chamfering, Taper Turning, Boring | 3 | offset rings in the Z-X plane | the lathe plane, the nose offset (#4934 to #4945) |
| Parting | 3 | zigzag rows (one plunge row) | the lathe plane (#4941) |
| Threading | 3 | not a base strategy: a thread cycle | a cycle record (#4944) |
| 3D Finish | 4 | zigzag rows (Parallel) or offset rings (Waterline) on a surface | a guide on a surface (#4953 to #4970) |
| Deburr | 4 | offset rings along an edge | the edge guide, cone contact (#4971, #4972) |
| Wire Contour | 5 | offset rings, count n (skims) | a guide pair (#4915 to #4917) |
| Sinker Burn, Sinker Side Burn | 5 | offset rings (an orbit) | the orbit guide (#4918, #4919) |
| 5-Axis Contour, Multi-Axis Contour, Swarf, Advanced Swarf | 6 | offset rings on the part | tool axis control (#4920 to #4926) |
| 5-Axis Parallel, 5-Axis Flow | 6 | zigzag rows on a surface | tool axis control (#4922, #4923) |
| Rotary Contour, Rotary Offset, Rotary Flow | 6 | offset rings on a wrapped plane | a wrapped work plane (#4927, #4929, #4930) |
| Rotary Parallel | 6 | zigzag rows on a wrapped plane | a wrapped work plane (#4928) |
| Rotary Guided | 6 | offset rings on a wrapped plane | a wrapped work plane; no issue yet |
| Multi-Axis Rough | 6 | for each level, the 2D strategy of that level | as 3D Pocket, with tool axis control (#4931) |
| Multi-Axis Deburr | 6 | offset rings along an edge | tool axis control (#4932) |

The count is 3 + 1 + 1 + 1 + 4 + 6 + 1 + 1 + 1 + 1 + 1 + 2 + 4 + 2 + 3 + 1
+ 1 + 1 + 1 = 36.

This list is a plan of fit only. No issue is filed for a kind that has no
issue now. A later milestone designs its own stages.

## 2. The core engine and the four base strategies

### 2.1 The chain of stages

The K0 data flow stays: `region -> guide -> order -> load -> link ->
entry/exit`. Revision 3 adds five stages and one stage function. The new
items are marked `NEW`.

```text
recipe          validates the choices; picks the base strategy (2.3)
  |
region   (1)    clearing region, walls, islands
  |
seed     (6s)   NEW function of the entry stage: the entry point S (auto or picked)
  |
boundary (1a)   NEW stage: the boundary field R(phi) about S
  |
distance (1b)   NEW stage: the island-aware distance field g(p) from S (fronts only)
  |
guide    (2)    spiral / fronts / rings / rows
  |
order    (4)    direction; branch order (A, then B); start points
  |
load     (3)    the load limit check (section 5); hairpin turns (3h, NEW) for fronts
  |
link     (5)    stay down or lift with a reason
  |
entry/exit (6)  exact helix and flat circle; lead-out; plunge only in a cleared column
  |
finish   (7)    NEW stage: one closed wall lap for each wall, with tangent leads
  |
fit      (8)    NEW stage: G2/G3 arcs and G1 lines within 0.005 mm
  |
converter       camcraft-motion (unchanged role: kernel plan to toolpath)
```

- The `Stage` enum (`crates/pathkernel/src/verdict.rs:9-19`) gets five new
  values: `Boundary`, `Distance`, `Hairpin`, `Finish` and `Fit`. Each refusal of a new stage names its own stage.
- Each new stage is a pure function of its inputs (as K0 law L1 asks).
- Each new stage returns `Verdict<T>` or `Refusal`, as the K0 stages do.
- The seed is a function of the entry stage, because the entry point is
  an entry choice (decision 6). It runs early, because the fields need S.

### 2.2 The base strategies

A base strategy is a fixed set of stage choices. The recipe of an
operation picks one and sets its parameters. The recipe has no geometry
code of its own.

#### Morphing spiral

| Item | Value |
|---|---|
| Input | S; the start radius r0 (the flat circle radius); the step; the boundary field R(phi) about S; an optional cap |
| Output | one continuous spiral curve from radius r0 to R(phi), then the closing loop on R(phi): a full 360 degree lap on a round wall, the contour of the wall on any other (3.1) |
| Stages | seed, boundary, guide (spiral), order, load (check only), link, entry (helix and flat circle), finish, fit |
| It never does | break the spiral; reverse the turn direction (0 CW steps for a CCW spiral); make a radial step per turn above the step; leave the clearing region; cross itself |
| The planner picks it | when the operation default is the spiral (2D Adaptive Spiral, 2D Pocket Adaptive, Circular, Bore), or as the opening of the fronts (with a cap) |
| When it cannot cover | the boundary field is not continuous, or the region seen from S does not cover the clearing region (2.4) |
| Next strategy | edge-walking fronts |

#### Edge-walking fronts

| Item | Value |
|---|---|
| Input | S; the step; the opening spiral (a morphing spiral with a cap); the distance field g(p) about S |
| Output | the strokes: one stroke for each front g = rho, each with one hairpin turn; split into branches at the islands; each branch ends at the cut locus |
| Stages | seed, boundary (for the opening spiral), distance, guide (fronts), order (branches), load (hairpin and check), link, entry, finish, fit |
| It never does | cut ahead of its front (each point has g <= rho); leave the clearing region; cut a full-width slot; take more new material per stroke than the step |
| The planner picks it | 2D Adaptive Trochoidal; or as the next strategy after the spiral |
| When it cannot cover | a part of the clearing region is narrower than the smallest hairpin (4.3), or is not reachable from S |
| Next strategy | offset rings |

#### Offset rings (waterline)

| Item | Value |
|---|---|
| Input | the walls; the step; the ring reference (Part, Boundary, Band of K0) |
| Output | closed rings parallel to the walls (the K0 guide `Rings`), spaced by the step or by the engagement law (`ConstantEngagement { reach: Rings }`) |
| Stages | region, guide (rings), order, load (check), link, entry, finish, fit |
| It never does | open with a full-width slot (the 100 % engagement slot of #7377); a first ring needs a cleared column or a helix opening |
| The planner picks it | 2D Pocket Waterline and Offset rings, 2D Offset; or as the next strategy after the fronts |
| When it cannot cover | a ring breaks into pieces that no link can join, or the first ring has no legal opening |
| Next strategy | zigzag rows |

#### Zigzag rows

| Item | Value |
|---|---|
| Input | the angle; the step; the closing ring choice (K0 guide `Rows`) |
| Output | parallel rows, joined at their ends, and one closing ring |
| Stages | region, guide (rows), order, load (check), link, entry, finish, fit |
| It never does | space the rows wider than the step; cut a row in full width where no opening is cleared |
| The planner picks it | 2D Pocket Zigzag, Face; or as the last strategy |
| When it cannot cover | no row can start at a legal entry |
| Next strategy | none: the plan is refused |

### 2.3 Selection and override (decisions 5 and 7)

- The operation sets the default strategy (the table of 1.2).
- The user can override the strategy. The override is a new field of the
  operation. Its name is set by the recipe PR, not here.
- The fallback chain has one fixed order: morphing spiral, edge-walking
  fronts, offset rings, zigzag rows. The planner starts at the default of
  the operation and tries only the strategies after it.
- Each try that fails gives one `Fallback` record (`verdict.rs:112`): the
  strategy asked, the strategy used, and the named reason. The app shows
  each record as one status line note. This is K0 law L4.
- A strategy that the user picked does not fall back. If it cannot cover
  the shape, the plan is refused with the reason and a fix text that names
  the next strategy (Q15,
  [`4895-strategy-fallback-order.md`](../decisions/4895-strategy-fallback-order.md)).
- The next strategy must meet every law, the load limit included. A
  fallback is never a worse path with a warning only. The 100 % engagement
  slot is never a fallback: it is a refusal (`FULL_WIDTH_SLOT`).
- When the last strategy fails, the plan is refused with
  `NO_STRATEGY_COVERS`. The refusal lists each strategy that was tried and
  its reason.

### 2.4 When a strategy "cannot cover"

Each test is a named result of a stage, not a guess of the recipe.

| Strategy | Test | Reason name |
|---|---|---|
| morphing spiral | R(phi) has a jump above the step between two neighbour rays | `FIELD_JUMP` |
| morphing spiral | the area of the clearing region outside the convex corner places (5.3) that is not inside the spiral disc set (`S + r u(phi)`, `r <= R(phi)`) is above 0.1 mm2 (the K0 completeness guard) | `SPIRAL_NOT_STAR` |
| edge-walking fronts | a passage of the clearing region is narrower than the smallest hairpin needs | `FRONTS_NO_ROOM` |
| edge-walking fronts | a piece of the clearing region has no path from S | `FRONTS_NOT_REACHED` |
| offset rings | the first ring has no cleared opening and no helix fits | `RINGS_NO_OPENING` |
| zigzag rows | no row has a legal entry | `ROWS_NO_ENTRY` |

A clearing region with several pieces gets one seed for each piece. Each
piece is planned on its own, in the order of the order stage.

## 3. The mutation (decision 3)

### 3.1 The blend

The morphing spiral is a continuous blend of a circle toward the boundary
field:

```text
r(phi, t) = r0 + (R(phi) - r0) * t
theta     = the total turn angle from the spiral start, 0 .. 2 pi N
phi       = theta mod 2 pi            (the polar angle about S)
t         = theta / (2 pi N)          (0 at the flat circle, 1 at the boundary)
N         = ceil( max over phi of (R(phi) - r0) / step )
```

- The radial step per turn at the angle phi is `(R(phi) - r0) / N`. By the
  choice of N, it is at most the step at each phi.
- Control 4 confirms the formula: r0 = 3, cap 20, thus `(20 - 3) / 1.6 =
  10.6`, N = 11, and the largest radial step is `17 / 11 = 1.545`. The
  control states 11 turns and a largest step of 1.545.
- R(phi) is the boundary field (stage 1a, section 4.1):

```text
R(phi) = min( cap, ray distance from S to the clearing boundary at the angle phi )
```

- Control 4 (with an island): `R(phi) = min(20, ray distance to the outer
  wall, ray distance to the pin)`. "Wall" means the clearing boundary: the
  circle R45.8 about the pocket centre X0 Y0, and the circle R19.2 about the
  pin centre X0 Y5. S is the midpoint of the -30 deg ray between the two
  clearing circles: 14.45 along the ray from each. (The shortest distance
  from S to the outer clearing circle is 14.35.)
- Control 2 (no island, no cap): R(phi) is the ray distance from S to the
  clearing boundary of the T pocket. The convex corners of the spiral
  boundary are rounded R2 (the "Pass criteria" comment). The T region is
  star-shaped from X0 Y28: each ray from S meets the clearing boundary one
  time. The law pins the step, not the turn count (Q1,
  [`4895-controls-pin-the-step.md`](../decisions/4895-controls-pin-the-step.md)).
- Control 1 (round pocket, S at the centre): R(phi) is constant. The
  spiral is an Archimedean spiral. The formula gives 12 turns. The spiral
  then ends with a full 360 degree lap on R (two 180 degree arcs), not a
  half turn; a lead-out arc follows in the finish stage (4.5). The count
  of "about 12.5" in the issue is a measured "about", not a pinned number
  (Q2).
- Control 2 and any non-circular wall: the closing path follows the contour
  of the wall (G1 polyline and the R4 G2 corner arcs). There is no
  circular lap.

### 3.2 The parameters that an operation type sets

| Parameter | Meaning | Who sets it | Control value |
|---|---|---|---|
| strategy | one of the four base strategies | operation default; user override | spiral (1, 2); fronts (3, 4) |
| step | the stepover (the load) | operation (optimal load x tool diameter) | 1.6 (20 % of D8) |
| r0 | the radius of the flat circle and the spiral start | the helix diameter / 2 | 3 |
| cap | the largest R of a confined spiral | recipe | none (1, 2); 20 (4) |
| corner round | the radius of the convex corners of the spiral boundary | recipe | 2 (control 2) |
| direction | climb or conventional | operation | climb |
| leave | the stock to leave on the walls | operation | 0.2 |
| S | the entry point | the seed (auto) or the user pick | centre (1); X0 Y28 (2 and 3, Q3); 4: see 6.4 |
| helix | diameter and angle | operation (the existing entry fields) | D6, 3.0 deg |
| hairpin | turn-back radius, return offset, wall stop, shortened list | recipe | R2.5, 5, 3.3, 4.0 / 3.2 / 2.4 at step 1.6, scaled with the step (Q5) |
| finish leads | lead-in and lead-out kind and radius; lift | operation | see 6.1 to 6.4 |

The cap is 2.5 x the tool diameter (Q10,
[`4895-spiral-cap.md`](../decisions/4895-spiral-cap.md)). The hairpin numbers scale
with `step / 1.6` (Q5,
[`4895-hairpin-shortening.md`](../decisions/4895-hairpin-shortening.md)).

### 3.3 The entry point (decision 6)

- The seed function computes S when the user picks none. The final rule
  is its own issue (Q9). Until then, it takes the centre of the largest
  inscribed circle of the clearing region and names it on the status line
  ([`4895-controls-pick-the-seed.md`](../decisions/4895-controls-pick-the-seed.md)).
  The point must pass the check below.
- The user can pick S. The pick refusal of #3327 changes: the pick is
  allowed, and the seed function checks it.
- Check of a picked or a computed S:
  - S is inside the clearing region of its piece. Else `SEED_OUTSIDE`.
  - The helix disc (radius r0 about S) is inside the clearing region.
    Else `SEED_NO_ROOM`, with the place and the smallest distance found.
  - The helix does not cross a keep-out area. Else `SEED_KEEP_OUT`.
- A pick that fails is refused. It is not moved to a better point
  silently. The fix text says how far the point must move.

## 4. The new stages

Each stage is specified in one table with fixed rows: name, `Stage` value,
position, inputs, outputs, invariants, refusals, law test. The types are
given in words. The recipe PR or the stage PR sets the Rust names.

### 4.1 Boundary field (stage 1a)

| Row | Specification |
|---|---|
| Name | boundary field |
| `Stage` value | `Boundary` |
| Position | after region (1) and the seed; before distance (1b) and guide (2) |
| Inputs | the kernel region (its clearing region and walls); S; the cap (optional); the corner round radius; the number of rays (3600, the count of the "Pass criteria" comment); the tolerance |
| Outputs | a boundary field: for each ray angle, the ray distance R from S to the first hit on the clearing boundary, capped; the hit kind (outer wall, island, cap); the convex corners rounded by the corner round radius; the convex corner places (5.3); the area of the clearing region outside the spiral disc set and outside the convex corner places, with its pieces as gaps |
| Invariants | R(phi) > r0 for each phi; R is continuous within the step between two neighbour rays, else a named result; the field is the same for the same inputs (pure); each point `S + R(phi) u(phi)` is inside the clearing region within the tolerance |
| Refusals | `SEED_OUTSIDE` (S not in the region); `FIELD_TOO_SMALL` (R(phi) <= r0 on some ray: the flat circle touches a wall); `FIELD_JUMP` and `SPIRAL_NOT_STAR` are results for the strategy choice (2.4), not plan refusals |
| Law test | `boundary_field`: on the controls 1, 2 and 4, R(phi) on 3600 rays equals the exact ray distance within 0.001; control 1 gives a constant field; control 2 gives zero uncovered area outside its six convex corner places (6.2); control 4 gives the cap 20 on the rays that do not meet a wall within 20 |

### 4.2 Distance field, island-aware (stage 1b)

| Row | Specification |
|---|---|
| Name | distance field |
| `Stage` value | `Distance` |
| Position | after the boundary field (1a); before guide (2). Only the fronts strategy uses it |
| Inputs | the clearing region (outer boundary and islands, each a chain of lines and arcs); S; the step; the first front (the radius of the opening spiral); the tolerance |
| Outputs | the field g(p): the length of the shortest path from S to p inside the clearing region; the fronts g = rho for rho = rho0, rho0 + step, ..., up to the largest g; each front as a list of exact pieces (arcs about S or about a wall vertex, involutes of island arcs); the branches where a front splits at an island; the cut locus (the points with two or more shortest paths) |
| Invariants | each front lies in the clearing region; two neighbour fronts are exactly one step apart along the gradient of g (the gradient has length 1); the pieces of one front join with a tangent; each branch ends at the cut locus or at a wall; the field is pure |
| Refusals | `FRONTS_NOT_REACHED` (a piece of the region has no path from S); `DIST_WALL_KIND` (a wall piece is not a line or an arc); `DIST_TOO_MANY` (the number of fronts or front pieces is above the work bound; the bound is a const of the stage) |
| Law test | `distance_field`: control 4 against the closed form (below) within 0.001 at 10 000 sample points; a fast-marching grid of 0.1 mm as an independent check within 0.15; the fronts 1.6 apart within 0.001 |

The shortest path has three forms in control 4 (a convex round island):

1. S sees p: the path is the straight line. `g(p) = |p - S|`. The front
   piece is an arc about S.
2. The pin hides p from S: the path goes on the tangent from S to the pin
   clearing circle (R19.2), wraps the circle by the angle w, and leaves on
   the tangent to p. `g(p) = T + 19.2 * w + L`, with T = 27.63 (the
   tangent length from S: `sqrt(33.648^2 - 19.2^2)`) and L the length of
   the tangent out. The front piece is an involute of the pin circle.
3. Two paths of the same length reach p, one on each side of the pin. p is
   on the cut locus. The two branches meet there.

The general construction (islands of lines and arcs, a non-convex outer
wall):

- The shortest path inside a region with walls of lines and arcs is a
  chain of straight segments and wall arcs. It bends only at reflex wall
  vertices and on convex arcs of the walls (shortest paths among
  obstacles: Lee and Preparata 1984; Mitchell 1996; Hershberger and Suri
  1999).
- The stage builds the shortest path map: the regions of the plane that
  share the same last bend. In each region, g is the distance to the last
  bend plus the path length to that bend.
- Thus each front piece is an arc about S, an arc about a reflex vertex,
  or an involute of a wall arc. Each is an exact curve. The fit stage (8)
  turns the involutes into tangent biarcs.
- The cut locus is the set of the boundaries of the map regions where two
  paths have the same length. In a region with no island, the cut locus is
  part of the medial axis of the region seen from S.
- The decision file `4895-distance-field-exact.md` records why the field
  is exact and the grid is only a check.

The branch split:

- A front splits into two branches where an island cuts it. Branch A is the
  branch on the side with the wider passage between the island and the
  outer wall. It is cut first.
- After branch A ends at the cut locus, the tool lifts. It moves to cleared
  material behind the first front of branch B. It goes down there (a
  plunge in a cleared column, proof `InColumn`). It walks branch B.
- Control 4: branch A is under the pin (the 40 mm passage); branch B is
  over the pin (the 30 mm passage). Both end at the cut locus (rho 84.0 at
  the outer wall).
- At the same width, the branch that starts closer to S is first; then the
  lower polar angle about S (Q17,
  [`4895-branch-order.md`](../decisions/4895-branch-order.md)).

### 4.3 Hairpin turn (stage 3h)

| Row | Specification |
|---|---|
| Name | hairpin turn |
| `Stage` value | `Hairpin` |
| Position | stage 3 (load), as the load kind of the fronts strategy; after order (4); before link (5). It changes the pass shape only (K0 decision 3: load control changes the pass shape, nothing else) |
| Inputs | the ordered fronts and branches; the distance field g; the clearing region; the step; the turn-back radius (2.5); the return offset (5, the turn-back diameter); the wall stop (3.3); the shortened turn-back list (4.0, 3.2, 2.4); the direction (climb) |
| Outputs | for each front, one stroke: the cut along the front, the turn-back, the return, the biarc into the next front; a note for each shortened turn-back; a feed class for each move (cut, turn, corner) |
| Invariants | each move is inside the clearing region; each point of each move has g <= rho of its own front (never ahead of the front), within the tolerance; the new material of each stroke is at most the step (section 5); all joints are tangent (break below 1 deg) |
| Refusals | `HAIRPIN_NO_ROOM` (no turn-back of the list fits); `HAIRPIN_AHEAD` (a move has g > rho + tolerance); `HAIRPIN_LEAVES` (a move leaves the region); `LOAD_OVER` (section 5) |
| Law test | `hairpin_turns`: on control 4, each stroke has exactly one hairpin; g <= rho on each move at 0.05 mm sampling; each return ends at least the wall stop from the island; each shortened turn-back has a note and a value from the list |

One stroke, in order:

1. Cut along the front g = rho in the climb direction (G3 in control 4).
2. Turn back on a half circle of radius 2.5. The turn ends on the parallel
   front g = rho - 5 ("5 behind"). This material is cut already.
3. Return along the front g = rho - 5, in the other direction (G2 in
   control 4). The tool centre stops 3.3 before the clearing
   boundary of the island (Q6).
4. Join the next front g = rho + step with a tangent biarc. The biarc stays
   in cut material and behind the next front.

The shortening rule:

- The default turn-back diameter is 5.0 (radius 2.5).
- A stroke is "too short" when the default turn-back, the return and the
  biarc do not fit inside the region with g <= rho.
- Then the stage tries the next diameter of the list: 4.0, then 3.2, then
  2.4. It takes the first that fits.
- The list is fixed. It never goes below 2.4. 2.4 is 1.5 times the step:
  the return stays behind the last cut front by more than one step.
- If no diameter fits, the stroke is refused with `HAIRPIN_NO_ROOM`. The
  strategy result is `FRONTS_NO_ROOM`, and the fallback chain goes on
  (2.3).
- Each shortened turn-back is one `Note` with the stroke, the diameter
  used, and the place. In control 4, 2 of the 80 strokes need it.
- The decision file `4895-hairpin-shortening.md` records the rule.

Feed (decision 13):

- The helix and a ramp move at the ramp feed (`ramp_feed`,
  `crates/motion/src/approach.rs:160`).
- The turn-backs and the corner arcs follow "the existing corner-feed
  rules". For 2D milling that is the cut feed: no corner-feed rule exists
  (the only `CornerRule` is in sheet cutting,
  `crates/motion/src/sheet/rules.rs`). Each move carries a feed class, so a
  later 2D rule changes no geometry (Q7,
  [`4895-hairpin-feed.md`](../decisions/4895-hairpin-feed.md)).
- All other moves move at the cut feed.

### 4.4 Entry: the exact helix and the flat circle (stage 6, changed)

This is a change of the existing entry stage (`EntryKind::Helix`,
`crates/pathkernel/src/entry/mod.rs:50`). It is not a new stage.

| Row | Specification |
|---|---|
| Name | entry, helix kind |
| `Stage` value | `Entry` |
| Position | stage 6, as in K0 |
| Inputs | S; the helix diameter D_h; the typed angle a; the stock top Z_top; the clearance c (0.3 in the controls); the floor Z_f |
| Outputs | the helix moves; the flat circle on the floor; the proof `IntoMaterial { angle }` with the typed angle |
| Invariants | the angle of each helix move equals the typed angle within 0.01 deg; the helix ends exactly at the floor; the helix starts above the stock top by at least the clearance; the angle is never rounded to fit |
| Refusals | `SEED_NO_ROOM` (the helix does not fit, 3.3); `HELIX_ANGLE` (the angle is not above 0 or is above the tool limit, checked in the recipe) |
| Law test | `helix_entry`: on controls 1, 2 and 4, the angle is 3.0 +/- 0.01 deg, the end Z equals the floor, the start Z is Z+0.4454 |

The rule (decision 10):

```text
pitch      p  = pi * D_h * tan(a)                 (D6, 3.0 deg: p = 0.9879)
half-turns n  = ceil( (Z_top + c - Z_f) / (p / 2) ) (4.3 / 0.49393: n = 9)
start Z       = Z_f + n * p / 2                    (-4 + 4.4454 = Z+0.4454)
```

- Thus the helix has whole half-turns at the exact angle. The start lies
  between the clearance and the clearance plus a half pitch above the
  stock. The controls confirm it: 9 half-turns (4.5 revolutions) from
  Z+0.4454 to Z-4.
- The helix ENDS at the angle S where the spiral (or the first front)
  starts, and it STARTS `n` half-turns (n x 180 degrees) before S. Angles
  are about the helix centre. The last Z is the floor exactly.
- A flat circle of radius r0 follows on the floor: two whole half arcs,
  S to S + 180 degrees to S. There is NO shorter last half-turn. This is
  the answer to "the last half-turn becomes shorter" (Q8, measured by the
  maintainer on his reference programs; see
  [`4895-a1-exact-helix.md`](../decisions/4895-a1-exact-helix.md); the
  older reading in
  [`4895-helix-half-turns.md`](../decisions/4895-helix-half-turns.md) is
  superseded). The kernel code is `crates/pathkernel/src/entry/helix_exact.rs`;
  the law is `helix_entry`.

### 4.5 Finish (stage 7)

| Row | Specification |
|---|---|
| Name | finish |
| `Stage` value | `Finish` |
| Position | after the clearing plan of a level (after stage 6); before fit (8) |
| Inputs | the walls (outer and islands) of the level; the region cleared by the clearing plan; the tool; the direction (climb); the lead-in and lead-out kind and radius; the lift of the lead-out |
| Outputs | for each wall loop, one closed lap at the tool radius from the finished wall (leave 0), with a tangent lead-in and a tangent lead-out; the order of the laps; a plunge point in cleared material for each lap that cannot be reached at depth |
| Invariants | the lap covers the whole wall (720 of 720 boundary samples, "Pass criteria"); the lap closes on itself with an overlap at the lead; climb: the outer wall CCW, an island CW (with M3); the lead-in and the lead-out are tangent and stay in cleared material; the clearing plan before it left exactly the leave |
| Refusals | `FINISH_NO_LEAD` (no tangent lead fits in cleared material); `FINISH_UNCLEARED` (outside the convex corner places, the lap would cut more than the leave plus the fit tolerance; inside a convex corner place, more than the corner rest bound of 5.3 plus the fit tolerance: the clearing left too much) |
| Law test | `finish_lap`: on all controls, the lap covers 720 of 720 samples; the direction is CCW (outer) and CW (island); the lead-in and lead-out are tangent within 1 deg; the lead-out arc is R5 with a lift of 0.5 where the control says so |

The leave (decision 11):

- The clearing strategy plans on the clearing region. That region is the
  pocket minus (tool radius + leave). Thus the clearing leaves the leave
  by construction.
- Check: each clearing move keeps the tool at least 0.1995 from the
  finished walls (control 4: 0.2 minus 0.0005).
- Upper bound: outside the convex corner places (5.3), at most the leave
  plus the fit tolerance (0.205). Inside a convex corner place, at most the
  corner rest bound of 5.3 plus the fit tolerance. The finish lap takes the
  rest there; its load is exempt (5.1)
  (Q13, [`4895-leave-bound.md`](../decisions/4895-leave-bound.md), [`4895-convex-corner-place.md`](../decisions/4895-convex-corner-place.md)).
- The rest is measured from the finish lap: for each tool-centre point of
  the lap, the distance to the region that the clearing tool centre swept.
- 2D Contour uses this stage alone (one lap for each level).

### 4.6 Fit: the output (stage 8)

| Row | Specification |
|---|---|
| Name | fit |
| `Stage` value | `Fit` |
| Position | the last kernel stage, before the converter of `camcraft-motion` |
| Inputs | the plan with exact curves (lines, arcs, spirals, involutes, biarcs); the fit tolerance 0.005 |
| Outputs | the same plan with each curved cut as circular arcs (G2/G3) and each straight wall cut and plunge as lines (G1) |
| Invariants | the distance between the exact curve and its fit is at most 0.005 (Hausdorff, sampled at 0.05 mm and at each arc end); an exact arc stays one arc (no chords); joints of the fit are tangent (break below 1 deg) where the exact curve is smooth; G1 only on straight walls, plunges and straight links |
| Refusals | `FIT_NOT_REACHED` (a curve does not fit within 0.005 with the arc count bound); `FIT_CHORD` (a round wall would get line moves) |
| Law test | `arc_fit`: on all controls, zero G1 cutting moves on round walls; all clearing and finish cuts are arcs; the fit error is at most 0.005; control 4 has G1 only on its 2 Z plunges |

- Biarc fitting is from Bolton 1975 and Meek and Walton 1995 (section 12).
- The converter keeps each arc as an arc. The fit PR checks it. If the
  converter needs a change, that change is its own issue (one issue
  changes one shared stage).

## 5. The load limit (decision 8)

### 5.1 The rule

- The radial step per turn and the new material per stroke never exceed
  the step.
- Exempt are only: the finish lap (stage 7) and the corners (5.3). Each
  exempt reading is named in a note with its place.
- The planner refuses a plan that breaks the rule: `LOAD_OVER`, with the
  place, the reading and the step. In K0 revision 2 an over reading was a
  note (`over`, law L6). For the four base strategies it is now a refusal.

### 5.2 How it is measured

Two readings. Both must pass.

1. Construction reading (in the guide and hairpin stages):
   - Spiral: on 3600 rays from S, the distance between two neighbour
     crossings of the spiral with the ray. It must be at most the step
     (within 1e-6). By the blend formula, the largest value is
     `max (R(phi) - r0) / N`.
   - Fronts: the distance between two neighbour fronts along the gradient
     of g. It is the step by construction. The hairpin stage checks that
     the return and the biarc stay behind the front (g <= rho), so no move
     cuts new material outside its front band.
   - Rings and rows: the distance between neighbour rings or rows, at most
     the step.
2. Material reading (in the load stage, independent of the guide):
   - The load stage simulates the cleared area on a grid (the existing
     raster of `crates/pathkernel/src/load/law.rs`).
   - For each cutting move, it reads the radial width of new material in
     front of the tool (the depth of cut ae).
   - The limit is the step. As a contact angle on a straight cut: `acos(1 -
     step / R_tool)` (53.13 deg for step 1.6 and R 4).
   - A reading above `step x (1 + PLAN_TOL)` outside an exempt place is
     `LOAD_OVER`.
   - A move with full width (180 deg contact) outside a named slot is
     `FULL_WIDTH_SLOT`.

### 5.3 The corner terms: concave wall corners and convex corner places

Two terms name the corners. Both sit at the same places in a pocket, seen
from two sides. They exempt different guards.

- A sharp convex vertex of the clearing region is a vertex where the
  interior angle of the clearing region is below 180 deg. It lies opposite
  an inside corner of the finished wall (a corner that is concave as seen
  from the tool). Example: the six corners of the T clearing region at
  (+-45.8, 45.8), (+-45.8, 24.2) and (+-10.8, -45.8).
- The clearing region has no sharp concave vertex. The offset by the tool
  radius plus the leave turns each concave part into an arc.

**Concave wall corner (Q16, load limit).**

- A concave wall corner is an inside corner of the finished wall. Its load
  place is the disc of one tool radius about the sharp convex vertex of the
  clearing region opposite it.
- Inside a load place, the material reading can go above the step. It is
  a note, not a refusal.
- It exempts only the material reading of the load limit (5.2).
- This is the meaning of "corners" in decision 8 (Q16,
  [`4895-load-limit-check.md`](../decisions/4895-load-limit-check.md)). The first
  revision said "a concave corner of the clearing boundary". The clearing
  boundary has no such sharp corner, so the words named no place. The
  intent (the corners where the engagement rises) does not change.

**Convex corner place (the corner round).**

- A strategy can round a sharp convex vertex of the clearing region with a
  corner round of radius rho_c (the spiral boundary of control 2: rho_c =
  2). The corner sliver is the part of the clearing region between the
  sharp vertex and the corner-round arc.
- The convex corner place is the set of points within one tool radius of
  the corner sliver (the sliver with the tool-radius disc about it). With
  no corner round (rho_c = 0), the sliver is the vertex, and the place is
  the load place of the same corner.
- Each guard that the rounding touches uses the convex corner place in the
  same way:

| Guard | Outside the place | Inside the place |
|---|---|---|
| `SPIRAL_NOT_STAR` area (2.4) | counted (limit 0.1 mm2) | not counted |
| leave upper bound (4.5, Q13) | at most leave + 0.005 | at most the corner rest bound + 0.005 |
| `FINISH_UNCLEARED` (4.5) | the lap meets at most leave + 0.005 | the lap meets at most the corner rest bound + 0.005 |
| floor after clearing (6) | 0 mm2 reachable floor not cut | not counted: the finish lap takes the rest |
| floor after the finish lap (6) | 0 mm2 reachable floor not cut | 0 mm2 reachable floor not cut |

- The corner rest bound at a vertex with the interior angle theta is
  `(leave + rho_c) / sin(theta / 2) - rho_c`. For 90 deg, leave 0.2 and
  rho_c = 2: `2.2 x 1.4142 - 2 = 1.111`. For rho_c = 0: `leave / sin(theta
  / 2)` (0.283 at 90 deg).
- "Reachable floor" is the floor within one tool radius of the tool-centre
  region of its pass: the clearing region for the clearing, the lap region
  (leave 0) for the finish. A floor point that no tool position can reach
  (the corner of a pocket under a flat tool) is not a gap.
- The lower bound of the leave (0.1995) has no exemption.
- The decision is in [`4895-convex-corner-place.md`](../decisions/4895-convex-corner-place.md).

### 5.4 Where it is checked

| Where | What | Result on a break |
|---|---|---|
| recipe | the step is above 0 and at most the tool diameter | `Refusal` at the recipe |
| guide (2) | the construction reading of the spiral, rings and rows | `LOAD_OVER` |
| hairpin (3h) | g <= rho, and the construction reading of the fronts | `HAIRPIN_AHEAD`, `LOAD_OVER` |
| load (3) | the material reading of each cutting move | `LOAD_OVER`, `FULL_WIDTH_SLOT` |
| law suite | both readings again, on the plan after the fit stage | the law test fails |

The decision file `4895-load-limit-check.md` records why both readings
are kept.

## 6. The four controls (decisions 9 and 15)

- The controls are law tests. They are not byte-for-byte tests. Small
  numeric differences pass. A different strategy or a broken constraint
  fails.
- The reference G-code is the maintainer's own. It is not in the
  repository. The tests use the setups and checks below only.
- The controls are a required test in the gate (decision 15). Each control
  joins the law suite in the PR that makes it pass (section 7). No control
  lands red.
- Where: the geometry checks are a module of the directory suite
  `crates/pathkernel/tests/laws/`. The checks that need the posted program
  (G-code hygiene, G1 count) are in the comparison harness of
  `camcraft-app`, as K0 says for whole-operation checks.
- The entry point S is given to each control as a user pick (3.3). Thus
  the controls do not depend on the seed rule (Q9).

Checks for all four controls ("Checks for all three" of the issue, and
control 4):

| Check | Measure | Stage that it pins |
|---|---|---|
| helix angle and floor | 3.0 +/- 0.01 deg; end Z = floor; start Z+0.4454 | entry (4.4) |
| spiral continuity | one curve, no break, 0 CW steps (CCW spiral) | guide, boundary (4.1) |
| step per turn | at most 1.6 on each of 3600 rays | guide, load (5) |
| tangent continuity | break below 1 deg at each joint | fit (4.6), hairpin (4.3) |
| containment | the tool centre inside the clearing region | all |
| no gouge | 0 mm2 swept outside the pocket | all; the verifier still runs |
| no uncut floor | "0 mm2 floor not cut away from convex corners" (the Pass criteria): after clearing, 0 mm2 of reachable floor not cut outside the convex corner places (5.3); after the finish lap, which takes the rest in the places, 0 mm2 of reachable floor not cut | guide, finish |
| finish direction | outer CCW, island CW | finish (4.5) |
| lead-in and lead-out | tangent; lead-out R5 with lift 0.5 (1, 2, 3) | finish (4.5) |
| G-code hygiene | G2/G3 for curved cuts; G1 only on straight walls and plunges; fit at most 0.005 | fit (4.6) |

### 6.1 Control 1: round pocket, centred spiral

| Item | Value |
|---|---|
| Setup | D50 round pocket; tool D8 flat; depth 4; optimal load 20 % (step 1.6); leave 0.2 (decision 11); climb, M3 |
| Entry | helix at X0 Y0, path diameter 6, 3.0 deg, then a flat circle |
| Strategy | morphing spiral, R(phi) constant (Archimedean) |
| Needs | exact helix; one continuous CCW spiral of about 12.5 turns; max radial step 1.6; closed wall lap; no G1 chords; tangent lead-in; tangent lead-out with lift (G3 R5, lift 0.5) |
| Tolerance | angle +/- 0.01 deg; step at most 1.6; tangent break below 1 deg; fit 0.005 |
| Pins | entry (4.4), boundary (4.1), guide spiral, load (5), finish (4.5), fit (4.6) |
| Turn count | reported, not pinned (Q2) |
| Corner places | none: the clearing boundary is one circle, with no sharp convex vertex. The rule of 5.3 changes nothing |

### 6.2 Control 2: T pocket, one morphing spiral

| Item | Value |
|---|---|
| Setup | T pocket in a 100 x 100 square. Bar X-50..50, Y20..50. Stem X-15..15, Y-50..20. Floor Z-4. Tool D8 flat; step 1.6; leave 0.2; climb |
| Entry | helix at X0 Y28: 9 half-turns, then the flat circle R3 |
| Strategy | morphing spiral with r0 = 3, R(phi) the ray distance to the clearing boundary, convex corners rounded R2 |
| Needs | one continuous CCW mutated spiral with a step of at most 1.6; each loop differs in shape from the one before; the outer loops follow the outline (Pearson r 0.99 or more); an S-lead into a CCW contour at the 4 mm offset; an R5 lead-out with 0.5 lift; no fallback to rings |
| Tolerance | as control 1; Pearson r at least 0.99; fit 0.005 |
| Pins | boundary (4.1), the mutation (3.1), guide spiral, load (5), finish (4.5), fit (4.6); the no-fallback rule (2.3) |
| Turn count | reported, not pinned (Q1); the S-lead is checked for the tangent only (Q14, [`4895-finish-leads.md`](../decisions/4895-finish-leads.md)) |

Worked check of the corner rule on control 2 (a numeric probe of the
geometry, with no code of the kernel: the spiral is taken to sweep the
whole rounded clearing region; grid 0.1 mm, lap samples 0.02 mm):

| Guard | Without the convex corner place | With the convex corner place |
|---|---|---|
| `SPIRAL_NOT_STAR` area | 5.04 mm2 (exact 6 x 2^2 x (1 - pi/4) = 5.15) above 0.1: fallback, the control fails | 0.000 mm2 outside the places: pass |
| leave upper bound and `FINISH_UNCLEARED` | the lap meets 1.111 at the six corners, above 0.205: refused | 0.200 outside the places (limit 0.205); 1.111 inside (bound 1.111): pass |
| floor after clearing | 25.8 mm2 not cut ("convex corners included"): fails | 0.000 mm2 away from the places: pass |
| floor after the finish lap | - | 0.000 mm2: the lap takes the rest |

### 6.3 Control 3: T pocket by edge walking

| Item | Value |
|---|---|
| Setup | the T pocket of control 2 (#7378) |
| Strategy | edge-walking fronts |
| Needs | fronts exactly 1.6 apart; pure G3 clearing; one hairpin per front, inside the region; the bar branch before the stem branch; 0.2 left on the walls |
| Tolerance | front spacing 1.6 within 0.001 (the distance field law test); fit 0.005 |
| Pins | distance (4.2), order (branch order), hairpin (4.3), load (5), fit (4.6) |
| Corner places | the six convex vertices of control 2, with the corner round R2; the rule of 5.3 applies as in control 2 |
| Inputs | S at X0 Y28 (a pick), the helix and finish of control 2, an opening spiral with cap 20; the range of rho is reported (Q3, Q4, [`4895-control3-setup.md`](../decisions/4895-control3-setup.md)) |

### 6.4 Control 4: round pocket with a round island

| Item | Value |
|---|---|
| Setup | round pocket D100 at X0 Y0; round pin (island) D30 at X0 Y5; depth 4; tool D8 flat; load 1.6; 0.2 left on both walls; climb |
| Clearing region | between the circle R45.8 about X0 Y0 and the circle R19.2 about the pin centre X0 Y5 |
| Corner places | none: both walls are round, so the clearing boundary has no sharp convex vertex. The rule of 5.3 changes nothing; the floor check covers the whole floor |
| Entry | S on the ray from the pin centre at -30 deg, midway between the two clearing circles (14.45 along the ray from each): S = X29.1395 Y-11.8237; helix D6, 3 deg, 4.5 revolutions from Z+0.4454 to Z-4; then the flat circle |
| Opening | a confined spiral of 11 turns: r = r0 + (R(phi) - r0) * t, R(phi) = min(20, distance to the outer wall, distance to the pin); all G3; max radial step 1.545 |
| Fronts | g = shortest path from S in the region (straight where S sees p; else tangent, wrap, tangent out); rho = 21.6 .. 84.0, step 1.6; arcs about S and involutes of the pin, joined with a tangent |
| Branches | branch A (under the pin, the 40 side) first; lift; rapid to cleared material behind the first front of B; plunge; branch B (over the pin, the 30 side); both end at the cut locus (rho 84.0) |
| Strokes | 40 in branch A and 40 in branch B; one hairpin each: cut (climb), R2.5 turn-back, return 5 behind (G2), tangent biarc into the next front; never ahead of the front (g <= rho); the return stops 3.3 from the pin wall; tighter turn-backs 4.0 / 3.2 / 2.4 only for a short stroke (2 of 80) |
| Finish | plunge into cleared floor; full circle with tangent R5 lead-in and lead-out: outer wall R46 CCW; pin R19 CW |
| Checks | G2/G3 only, except the 2 Z plunges (G1); the clearing keeps at least 0.1995 from the finished walls; the whole floor (inside R50, outside the pin R15) is reached on a 0.25 grid |
| Tolerance | step at most 1.545 in the spiral and 1.6 in the fronts; g <= rho within 0.001; leave at least 0.1995; fit 0.005; the stroke counts and the length (about 6.5 m of feed) are reported, not pinned (decision 9) |
| Pins | seed (3.3), boundary (4.1), distance (4.2), order (branches), hairpin (4.3), link (the lift between branches), entry (4.4), finish (4.5), fit (4.6), load (5) |

A floor sample that no move reaches is a `Gap`. The plan is then
`Incomplete`, and the law test fails.

## 7. Build order (decision 18)

### 7.1 Before milestone a

1. #5332 (the merge of `side/path-kernel` into `main`) lands first
   (decision 16).
2. The baseline of the old planner for the four controls is recorded
   (step 1 of #4895; step 1 "Baseline" of **Path kernel on main**).
3. This design PR is reviewed and merged before code (decision 17).

### 7.2 Milestone a: helix, flat circle, morphing spiral, finish

| PR | Shared stage | Law tests that turn green | Stays old |
|---|---|---|---|
| a1 | entry (6): the exact helix, the flat circle (4.4) | `helix_entry` | all kinds |
| a2 | entry (6): the seed and the pick check (3.3); the #3327 pick becomes allowed | `seed_pick` | all kinds |
| a3 | boundary (1a): new stage (4.1) | `boundary_field` | all kinds |
| a4 | guide (2): the morphing spiral (3.1) | `spiral_guide` | all kinds |
| a5 | load (3): the load limit refusal (5); `STOCK_REACH_ELSEWHERE` no longer applies to the spiral | `load_limit` | all kinds |
| a6 | finish (7): new stage (4.5) | `finish_lap` | all kinds |
| a7 | fit (8): new stage (4.6) | `arc_fit` | all kinds |
| a8 | none: the recipe of 2D Adaptive (Spiral) and 2D Pocket (Adaptive) | control 1, control 2 | the default; posting held |
| a9 | none: the recipe of 2D Contour (finish stage only) | the Contour laws | the default; posting held |

### 7.3 Milestone b: edge-walking fronts and islands

| PR | Shared stage | Law tests that turn green | Stays old |
|---|---|---|---|
| b1 | distance (1b): new stage (4.2) | `distance_field` | all kinds |
| b2 | order (4): the branch order and the cut locus ends | `branch_order` | all kinds |
| b3 | hairpin (3h): new stage (4.3) | `hairpin_turns` | all kinds |
| b4 | link (5), only if the lift between branches and the plunge in a cleared column need a change | the link rule | all kinds |
| b5 | none: the recipe of 2D Adaptive (Trochoidal) on the fronts | control 3, control 4 | the default; posting held |

### 7.4 Milestone c: offset rings and zigzag rows

| PR | Shared stage | Law tests that turn green | Stays old |
|---|---|---|---|
| c1 | guide (2) or load (3): offset rings with the load limit and no full-width opening | `rings_limit` | all kinds |
| c2 | guide (2): zigzag rows with the load limit | `rows_limit` | all kinds |
| c3 | none: the recipes of 2D Pocket (Waterline, Offset rings, Zigzag, Auto) and 2D Offset | their laws and comparisons | the default; posting held |

### 7.5 Fit with **Path kernel on main**

- Each PR branches off `origin/main` as `issue/N-<slug>`. No side branch.
- One issue changes one shared stage. Each row a1 to c2 is one issue. A
  stage gap found later gets its own issue (step 3 of #4895).
- A recipe PR (a8, a9, b5, c3) changes no shared stage.
- A stage PR runs the kernel laws and the comparison of every operation at
  step 3 (Comparison and laws) or later. Its body lists each reading that
  moved (old and new) with the cause.
- Posting stays refused for each kernel path until the switch PR of its
  kind. The switch PR comes on the word of the maintainer.
- At the switch of 2D Adaptive, #7374, #7375 and #7376 close as "fixed by
  the core", and #7378 closes with milestone b (step 5 of #4895).
- Each PR is under the safety floor: `effort:high` or more, and the review
  of decision 15 (counted review, review audit, `Maintainer:` line).

## 8. Risks and the Prime Directive

### 8.1 Each refusal by name

| Name | Stage | When |
|---|---|---|
| `SEED_OUTSIDE` | Entry (seed) | S is not in the clearing region |
| `SEED_NO_ROOM` | Entry (seed) | the helix disc does not fit about S |
| `SEED_KEEP_OUT` | Entry (seed) | the helix crosses a keep-out area |
| `HELIX_ANGLE` | Recipe | the helix angle is not above 0, or is above the tool limit |
| `FIELD_TOO_SMALL` | Boundary | R(phi) <= r0 on a ray |
| `FIELD_JUMP` | Boundary (strategy result) | the field jumps by more than the step |
| `SPIRAL_NOT_STAR` | Boundary (strategy result) | the spiral disc set does not cover the region outside the convex corner places |
| `FRONTS_NOT_REACHED` | Distance | a piece of the region has no path from S |
| `DIST_WALL_KIND` | Distance | a wall piece is not a line or an arc |
| `DIST_TOO_MANY` | Distance | the front count is above the work bound |
| `FRONTS_NO_ROOM` | Hairpin (strategy result) | a passage is too narrow for the smallest hairpin |
| `HAIRPIN_NO_ROOM` | Hairpin | no turn-back of the list fits |
| `HAIRPIN_AHEAD` | Hairpin | a move goes ahead of its front |
| `HAIRPIN_LEAVES` | Hairpin | a move leaves the region |
| `LOAD_OVER` | Load, guide, hairpin | a reading above the step outside an exempt place |
| `FULL_WIDTH_SLOT` | Load | a 180 deg cut outside a named slot |
| `RINGS_NO_OPENING` | Guide (strategy result) | the first ring has no legal opening |
| `ROWS_NO_ENTRY` | Guide (strategy result) | no row has a legal entry |
| `NO_STRATEGY_COVERS` | Recipe | each strategy of the chain failed |
| `FINISH_NO_LEAD` | Finish | no tangent lead fits in cleared material |
| `FINISH_UNCLEARED` | Finish | the lap would cut more than the leave (outside a convex corner place) or the corner rest bound (inside one), plus the tolerance |
| `FIT_NOT_REACHED` | Fit | a curve does not fit within 0.005 |
| `FIT_CHORD` | Fit | a round wall would get line moves |

The names are proposals. The stage PR sets the final `const` names. Each
is a named `const`, as K0 asks.

### 8.2 The "incomplete" marks

- A floor gap (a sample of the 0.25 grid that no move reaches) is a `Gap`.
  The verdict is `Incomplete`. The path shows, and the post is blocked.
- A part of the region that the strategy cannot cover, after the whole
  fallback chain, is a refusal (`NO_STRATEGY_COVERS`), not an incomplete
  plan. The planner does not emit part of a strategy silently.

### 8.3 What blocks the post

- Until the switch PR of the kind: each kernel path (the experimental
  mark, **Path kernel on main**).
- After the switch: a `Refused` or an `Incomplete` verdict; a gouge,
  collision or crossing that the verifier finds; a `LOAD_OVER`.
- A `Fallback` does not block the post. It is always shown as a note.

### 8.4 Risks

| Risk | Control |
|---|---|
| The exact shortest path map is complex for many islands | the work bound `DIST_TOO_MANY`; a fast-marching grid as an independent check in the law test |
| The involute fit needs many arcs | the arc count bound and `FIT_NOT_REACHED`; biarcs keep the tangent |
| The load reading on the raster misses thin slivers (#4615, #4636) | the construction reading is the first check; the raster is the second |
| A flat circle or a helix in a narrow pocket | `SEED_NO_ROOM` before any guide work |
| A recipe hides a strategy change | law L4: one note for each `Fallback`; the controls fail on a different strategy |

## 9. Provenance (Clean-Room Protocol)

- The geometry comes only from the public sources of section 12.
- No HSMWorks code, text, UI strings, parameter names or output inspection
  is used. The control setups are the maintainer's own parts. Their
  reference programs are not in the repository and are not quoted.
- Each new module gets one provenance line that names its source of
  section 12.

## 10. Decisions taken in this document

| File | Decision |
|---|---|
| `docs/decisions/4895-k0-rev3-place.md` | where this document lives |
| `docs/decisions/4895-stage-spec-form.md` | how a stage is specified |
| `docs/decisions/4895-strategy-fallback-order.md` | the fallback order of the strategies |
| `docs/decisions/4895-distance-field-exact.md` | the exact construction of the distance field; the grid as a check |
| `docs/decisions/4895-hairpin-shortening.md` | the hairpin shortening rule |
| `docs/decisions/4895-load-limit-check.md` | how the load limit is checked |
| `docs/decisions/4895-helix-half-turns.md` | the start height of the helix from whole half-turns |
| `docs/decisions/4895-controls-pick-the-seed.md` | the controls give S as a user pick |
| `docs/decisions/4895-controls-pin-the-step.md` | the controls pin the step per turn, not the turn count (Q1, Q2) |
| `docs/decisions/4895-control3-setup.md` | the entry, opening and finish of control 3 (Q3, Q4) |
| `docs/decisions/4895-spiral-cap.md` | the cap of a confined spiral (Q10) |
| `docs/decisions/4895-hairpin-feed.md` | the feed of the turn-backs and corner arcs (Q7) |
| `docs/decisions/4895-depth-levels-entry.md` | the entry on each depth level (Q12) |
| `docs/decisions/4895-later-kinds-count.md` | 36 kinds outside phase 1 (Q11) |
| `docs/decisions/4895-leave-bound.md` | the two bounds of the leave (Q13) |
| `docs/decisions/4895-finish-leads.md` | the lead-in kind and its check (Q14) |
| `docs/decisions/4895-branch-order.md` | the branch order at an island (Q17) |
| `docs/decisions/4895-convex-corner-place.md` | one convex corner place for each guard that the corner round touches (review of PR #7428) |

## 11. What revision 3 replaces in the K0 record

- Stage 3, `ConstantEngagement { reach: Stock }`: "plans each cut on the
  in-process stock (the HSM planner, `adaptive::plan`). This is Adaptive."
  Replaced: Adaptive is the morphing spiral or the edge-walking fronts of
  the kernel, with the load limit of section 5.
- "Adaptive is then `Band` + `ConstantEngagement { reach: Stock }` on the
  same stages". Replaced by the table of 1.2.
- The K3 step "ConstantEngagement ... Stock (the HSM planner behind the
  load trait)". Replaced by milestone a and b.
- Law L6: "Each cut above `load x (1 + PLAN_TOL)` has an `over` note".
  For the four base strategies, such a cut is now a refusal (`LOAD_OVER`),
  except in an exempt place (5.3).
- The map row "2D Adaptive Trochoidal: Medial guide, Trochoidal load".
  Replaced: edge-walking fronts with the hairpin stage.
- The "Roadmap of all operation types": the later-kinds list of 1.4 adds
  the three new kinds and a base strategy for each kind.

All other parts of K0 revision 2 and of the record `## #4325` stay.

## 12. Public sources

- J. H. Bolton, "Biarc curves", Computer-Aided Design 7(2), 1975.
- D. S. Meek and D. J. Walton, "Approximating smooth planar curves by arc
  splines", Journal of Computational and Applied Mathematics 59, 1995.
- D. T. Lee and F. P. Preparata, "Euclidean shortest paths in the presence
  of rectilinear barriers", Networks 14, 1984.
- J. S. B. Mitchell, "Shortest paths among obstacles in the plane",
  International Journal of Computational Geometry and Applications 6, 1996.
- J. Hershberger and S. Suri, "An optimal algorithm for Euclidean shortest
  paths in the plane", SIAM Journal on Computing 28(6), 1999.
- J. A. Sethian, "A fast marching level set method for monotonically
  advancing fronts", Proceedings of the National Academy of Sciences 93,
  1996.
- H. Blum, "A transformation for extracting new descriptors of shape",
  1967 (the medial axis).
- M. Held, "On the Computational Geometry of Pocket Machining", Lecture
  Notes in Computer Science 500, Springer, 1991.
- M. Held and C. Spielberger, "A smooth spiral tool path for high speed
  machining of 2D pockets", Computer-Aided Design 41(7), 2009.
- M. B. Bieterman and D. R. Sandstrom, "A curvilinear tool-path method for
  pocket machining", Journal of Manufacturing Science and Engineering
  125(4), 2003.
- M. Otkur and I. Lazoglu, "Trochoidal milling", International Journal of
  Machine Tools and Manufacture 47(9), 2007.
- J. R. Stori and P. K. Wright, "Constant engagement tool path generation
  for convex geometries", Journal of Manufacturing Systems 19(3), 2000.
- F. L. Litvin and A. Fuentes, "Gear Geometry and Applied Theory", 2nd
  edition, Cambridge University Press, 2004 (the involute of a circle).
- ISO 6983-1 and EIA RS-274-D (G1, G2, G3 and the arc words).

## 13. Questions and their decisions

The first revision of this PR had 17 open questions. On the order of the
maintainer session (2026-12-17), each question took its recommended
answer (**Autonomous always**). The decision is in the file that the table
names.

Each question was judged against the list of the maintainer's own
decisions in `AGENTS.md`: a licence or clean-room question, the roster, a
rule change, a new dependency, a default flip. No question is on that
list. Thus no question needs the maintainer. The maintainer can still
change each decision on review.

| # | Question | Status | Decision | File |
|---|---|---|---|---|
| Q1 | Control 2 turn count (45 or about 46)? | decided | the law pins the step and the continuity; the count is reported | `4895-controls-pin-the-step.md` |
| Q2 | Control 1 "about 12.5 turns": what is the half turn? | decided (changed by the measurement) | 12 spiral turns by the formula; the closing loop is a full 360 degree lap on a round wall (not a half turn) and follows the contour on a non-circular wall; the count is reported | `4895-controls-pin-the-step.md`, `4895-docs-fix-measured-rules.md` |
| Q3 | Control 3: S, opening spiral, cap, range of rho? | decided | S at X0 Y28 (a pick); an opening spiral with cap 20; the range is a result | `4895-control3-setup.md` |
| Q4 | Control 3: the finish of control 2? | decided | yes: S-lead, CCW contour, R5 lead-out with 0.5 lift | `4895-control3-setup.md` |
| Q5 | Hairpin numbers: fixed, or scaled? | decided | recipe parameters, scaled with `step / 1.6` | `4895-hairpin-shortening.md` |
| Q6 | The 3.3 wall stop: from which reference? | decided | the tool centre to the clearing boundary of the island | `4895-hairpin-shortening.md` |
| Q7 | Which corner-feed rule for 2D milling? | decided | the cut feed (no 2D rule exists); each move carries a feed class | `4895-hairpin-feed.md` |
| Q8 | "The last half-turn becomes shorter"? | decided (changed by the measurement) | no shorter half-turn: the helix ends at S and starts n x 180 degrees before it; the flat circle is two whole half arcs S, S + 180, S | `4895-a1-exact-helix.md`, `4895-docs-fix-measured-rules.md` |
| Q9 | The rule that computes S? | decided | its own issue; until then the centre of the largest inscribed circle, named on the status line; the controls pick S | `4895-controls-pick-the-seed.md` |
| Q10 | The cap 20: fixed or scaled? | decided | 2.5 x the tool diameter, a recipe parameter | `4895-spiral-cap.md` |
| Q11 | 33 or 36 later kinds? | decided | list all 36 | `4895-later-kinds-count.md` |
| Q12 | Entry on each depth level; step down? | decided | one helix for each level in the cleared column above; the step down of the operation | `4895-depth-levels-entry.md` |
| Q13 | Upper bound of the leave? | decided | leave + fit tolerance (0.205) outside the convex corner places; the corner rest bound inside them | `4895-leave-bound.md`, `4895-convex-corner-place.md` |
| Q14 | Is the S-lead a required shape? | decided | a lead-in kind of control 2; the law checks the tangent only | `4895-finish-leads.md` |
| Q15 | A user-picked strategy that cannot cover? | decided | refuse; the fix text names the next strategy | `4895-strategy-fallback-order.md` |
| Q16 | The exempt "corners"? | decided | the disc of one tool radius about the sharp convex vertex of the clearing region opposite a concave wall corner (5.3) | `4895-load-limit-check.md` |
| Q17 | Branch order at the same width? | decided | the nearer branch first, then the lower polar angle about S | `4895-branch-order.md` |
