## #6374 - Thread plug geometry (slice S5)

**What was decided.** `camcraft_geometry::thread_plug::plug(original,
threads, options)` is a pure function on facets. It removes the crest,
root and flank facets of each modeled through thread of the set, fills
each end face again with the thread loop swapped for a circle polygon at
the bore radius, and adds a plain bore wall between the two circles. It
changes no world state and has no caller yet: the replace, restore and
drop commands, the callout record and the snapshot are slice S6a.

- The plan's rule holds: current facets = `plug(original, active
  threads)`. An empty set returns the original facets bit for bit, with
  the identity map. The set is sorted by id, so any order of the same set
  gives the same facets.
- Input per thread is `PlugThread`: the axis, the extent, the crest and
  root radii, the pitch and the root and crest widths (all detector
  measurements), the bore radius, and the facet indices of the thread
  faces and of the end faces. `from_find` builds it from an S2
  `ThreadFind`; the caller (S6a) maps record faces to facets with
  `SourceFaces`. `from_find` is native only, as the kernel edge of the
  geometry crate is.
- The result has the kept original facets in their order, then the new
  facets, and a map from each original facet to its new index (or none).
  S6a rebuilds `SolidRanges` and `SourceFaces` from that map.
- The vertices of every loop that is not replaced are kept, and the fill
  adds no vertex, so no T-junction can appear. The bore polygon vertices
  are shared by the end-face fill and the wall, and lie on the bore radius
  (projected along the axis onto the end plane).
- Refused by name, never approximated: a blind end (floor, bore, step,
  drill point; slice S15), a cone entry (chamfer, countersink; S16), a
  thread cut by another feature (the find cause, and also the geometry:
  a thread facet that borders a facet of neither its thread nor its end
  faces), an end that is not flat and square to the axis, and each class
  B1 cause (tapered, flank angle, multi-start, partial, pitch not
  constant), which is the forced path of S13. The ends are checked
  before the causes, so a blind or chamfered find names its end.
- Post-conditions (plan 6.6), all run on every result: closed and
  consistently wound (each directed edge has exactly one reverse); no new
  facet under the minimum area; no new
  vertex inside a bore radius minus the chord, inside the extent; each
  kept facet bit-identical; the bounding box unchanged; the volume change
  inside its window. `verify` runs the same checks on a given result, and
  also checks that the map is one to one onto the kept facets, in order.
- The volume post-condition refuses a non-finite change, expected value
  or window: a NaN or an infinity would make the comparison false and the
  check pass silently. Validation caps the pitch at `PLUG_MAX_PITCH_MM`
  and the chord at `PLUG_MAX_CHORD_MM`, because the chord widens both the
  radius check and the volume window.
- Four refusal guards cannot be reached from a closed input that passed
  the earlier checks. They stay as refusals (never a panic), each with its
  proof in a code comment:
  - a loop that meets two threads (`EndLoopAmbiguous`): at a loop vertex
    without a pinch, the facets outside the face form one edge-connected
    fan, so a thread facet would border a foreign facet, which the
    cut-by-feature check refuses first;
  - a boundary walk that does not close (`PinchVertex`, `FillFailed`): the
    boundary of a facet set is a cycle, so each vertex has as many boundary
    edges in as out, and with at most one out every walk closes;
  - in the fill, a zero normal, a flat loop and a hole without an outer
    loop (`FillFailed`) cannot come from a flat end face that passed the
    plane check. Unit pins reach them with hand-made loops.
- The volume window is `2 % x |expected| + sum(2 pi x root radius x
  length x chord)`. The expected net change is exact for a screw-symmetric
  thread between two planes square to its axis (Pappus over one full
  turn): the groove outside the bore radius is filled, the crest inside it
  is cut away, with the open axial width linear from `P - crest width` at
  the crest radius to the root width at the root radius. The shell term
  covers the faceting of both the modeled thread and the bore polygon,
  because each faceted surface lies within one chord of its true surface.
  The plan's "within 2 %" alone fails when the net change is near zero.

**Tolerances (plan Q14).** Named constants in
`crates/geometry/src/thread_plug.rs`; a later change of one is its own PR
with its pins.

| Constant | Value | Use |
|---|---|---|
| `PLUG_CIRCLE_CLEARANCE_MM` | 0.05 mm | the bore circle keeps this far from every other loop of the end face (plan 6.6 step 4) |
| `PLUG_RADIUS_TOL_MM` | 0.02 mm | a bore under the crest radius by more refuses; end loop vertices lie in the crest-root band within it (as `RADIUS_TOL_MM` of S2) |
| `PLUG_PLANE_TOL_MM` | 0.001 mm | end-face vertices lie on one plane |
| `PLUG_END_SQUARE_DEG` | 0.5 deg | end-face facet normals off the face normal, and the face normal off the axis (as `END_SQUARE_DEG` of S2) |
| `PLUG_DEFAULT_CHORD_MM` | 0.01 mm | default chord of the bore polygon; S6a passes the chord of the import |
| `PLUG_MIN_SEGMENTS`, `PLUG_MAX_SEGMENTS` | 12, 1024 | sides of a bore polygon |
| `PLUG_VOLUME_REL_TOL` | 2 % | relative part of the volume window (plan 6.6) |
| `PLUG_MAX_FACE_VERTICES` | 8192 | default of `PlugOptions::max_face_vertices`: boundary vertices of one end face that the fill takes; a larger face refuses (the fill is quadratic) |
| `PLUG_MAX_CHORD_MM` | 0.1 mm | the largest chord the options take; at the cap, the shell of the volume window is about 2.5 mm3 per mm of thread length on an M8 |
| `PLUG_MAX_PITCH_MM` | 10 mm | the largest pitch a plug thread takes (ISO 261 ends at 6 mm); a value that still overflows the analytic volume is refused by the finite check |
| `PLUG_BOUNDS_TOL_MM` | 1e-9 mm | the bounding box may move by this much |
| `PLUG_MIN_FACET_AREA_MM2` | 1e-9 mm2 | a new facet with less area refuses (post-condition, no sliver) |

**Why.** One snapshot and one pure function make shared end faces safe
(plan review blocker 1): restore of A after A and B is `plug(original,
{B})`, built from the clean snapshot. A pure function is testable without
a world, and S6a cannot apply a partial result, because a refusal returns
no facets.

**Considered and dropped.**
- Editing the current facets in place, per callout: breaks when two
  threads share an end face (review finding 1).
- Taking the facet ranges straight from the detector: S2 reports record
  face ids, not facet ranges, so the caller maps them.
- A Delaunay or constrained triangulation of the end face: it can add
  vertices or flip edges on kept loops. Ear clipping with hole bridges
  uses the loop vertices only. An ear must turn by more than about 1e-9
  rad (`orient > 1e-9 x longer side squared`): a flatter limit gave a
  sliver next to a kept thread loop on the two-thread plate.
- A bore polygon from the vertex count of the modeled thread: the import's
  chord is the stated rule (plan 6.6 step 4), so the side count comes from
  the chord.
- Checking the volume against a pure 2 % window: see the last bullet
  above.
- A `recognize` pin in this slice: the hole recogniser is in
  `camcraft-motion`, which depends on this crate. The exact bore radius of
  the wall vertices is pinned here instead; S8 pins Detect holes on a
  plugged model.

**Cost to change.** Low: one module and its test suite, no caller. A
change of a constant moves the refusal edges; the pins name each.
