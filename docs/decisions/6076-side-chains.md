## #6076 - Rotary Flow's guide picks become Side A / Side B chain selections

**Chosen:** the picked guide chains group into SIDE chains by connected
components - picks that connect end to end (endpoint match at the chain
machinery's micron vertex key) join into one ordered polyline per side, and
each further disconnected group is the next side (Side A, Side B, ... in
the grouping order; no explicit side field). Closure is the ANGULAR
EXTENT: each side's winding about the fitted/stated axis is read through
the unwrap's own law (exposed as `camcraft_motion::multiaxis::side_turns`),
and a side that does not wind a whole number of turns (within 0.05 turns)
refuses the full wrap by name in the program notes while the operation
falls back to the band between the sides as picked - never silent. The
swept-ball guard and the kernel interface are unchanged; the grouping
lives app-side (`operation::side_chains`), so only Rotary Flow's picks
group and every non-touching pick set resolves to the exact chains the
one-chain-per-pick walk always gave (the kernel's Lift digest pin and the
three-ring band pin stay byte-identical).

**Why:** the maintainer decided both halves on the issue thread
(2026-12-07): side assignment = connected components, closure = angular
extent (endpoint closure is not the test - a helix edge winds one turn and
passes, a partial arc refuses). The oval-with-angled-end report showed the
kernel receiving one chain per picked segment, so adjacent segments
(they meet at their corners) were refused as a crossed set, and non-adjacent
picks machined only the band between them - the partial wrap.

**Considered and dropped:**
- Capping the grouping at two sides with a refusal past them. Dropped: the
  shipped #2829 law lets three or more guide chains machine one band per
  adjacent pair with the shared boundary cut once, pinned by
  `three_ring_chains_cut_two_bands_and_the_boundary_once`; a two-side cap
  would regress that shipped behaviour, which neither the issue nor the
  maintainer's decisions named. The sides still read Side A / Side B for
  the two-side case the issue asks for; further sides keep counting
  (Side C, ...).
- An explicit side field set by the UI. Dropped: the maintainer chose
  connected components over it.
- Putting the closure note inside the kernel's `rotary_flow`. Dropped: the
  kernel's own digest pin (`the_lift_link_is_the_program_the_kernel_rode_before_spirals`)
  holds its notes verbatim, and the Lift program must stay the pre-spiral
  code path; the read is exposed from the kernel (`side_turns`) and the
  note is the app's, on the app's own note list.
- A loose fixed tolerance for "whole number of turns". Dropped in favour of
  0.05 turns with the reasoning in the code: a closed ring's unwrapped
  extent is exact to the vertex dust, a one-pitch helix edge to the mesh
  float, and an open loop is short by at most its one facet step; the
  smallest partial that matters is a quarter turn.

**Cost to change later:** the side count lives in the grouping (any number
of sides), so a future "exactly two slots" rule is one named refusal in
`drive_chains_of`'s RotaryFlow arm; the closure tolerance is one constant
(`CLOSURE_TOL_TURNS`).

## #6076 - closed sides pair vertex to vertex, not pick to pick

**Chosen:** the kernel re-anchors a closed side chain's walk. When both
boundaries of a band are physically closed rings (#6076's Side A /
Side B), the second chain is re-walked from its OWN vertex standing
nearest the first chain's start azimuth (deterministic: nearest azimuth
under the half-turn wrap, ties to the first vertex), and the pair then
takes the shipped whole-turn alignment (`align_pair`) and winding law
(`normalize_set`'s reversal) as before. The program note states the
re-anchor by name. The width the band then reads is the rings' own
axial offset, not a skew.

**Why:** the maintainer's second field report (2026-12-07, PR #6091):
picking the end loops of his oval-with-angled-end part on BOTH ends
refused with "the band is narrower than the tool" though the tool fits.
Root cause found by reproduction on the PR's own fixture
(`crates/app/tests/rotary_flow_sides.rs`): a closed side chain starts
where the user's first pick happened to land (the grouping preserves
pick order, and the feature walk decides winding from the mesh). The
kernel's matched-place pairing then winds the band against itself: the
measured band width jumped from the loops' own 33-37 mm to 40.5 mm
(Side B started at a different corner) and 37.0 mm (Side B picked
backwards). Skewed passes drift past the angled rim at the real part's
stations, where the radial push-out finds no clearance within
`PUSH_CAP` radii - the false refusal. The shipped fixture passed only
because its picks were SORTED to start both loops at corresponding
corners - an accident the user cannot reproduce by clicking.

**Considered and dropped:**
- Sorting/normalizing the start vertex app-side in `side_chains`.
  Dropped: pairing is the kernel's law - `align_pair`'s own module
  header says "the branch the second chain started on is arbitrary",
  and the N-chain band order (three-ring pin) pairs adjacent picks
  regardless of who produced them. The fix sits with the pairing
  (motion), where both band sides of a shared chain can be cut against
  one walk.
- Rotating `b`'s unwrapped TRACK (index rotation). Dropped during the
  fix: `normalize_set` may already have walked the track backwards, so
  track indices do not correspond to chain vertices; the rotation is
  computed from WORLD points and re-unwrapped, then the same winding
  law applies to the new walk.
- Choosing the anchor by minimizing the MEAN matched offset over all
  rotations. Dropped for the shipped case: the nearest-to-start anchor
  is one pass, deterministic, and reads the seam at the first chain's
  own start vertex; for congruent sides the two readings coincide.
- Refusing the mismatched set instead of pairing it. Dropped: the user
  picks by hand in any order; a refusal would put the kernel's phase
  accident in the user's face. The re-anchor is said in the notes.

**Cost to change later:** the law is one block in the band loop
(`rotary_flow.rs`) over three helpers in `rotary_flow_unwrap.rs`
(`closed_ring`, `pair_rotation`, `rotated_closed`); an app-side anchor
would move those three calls. The byte-identity for already-paired
sets (`j = 0` means untouched) is pinned by the unchanged Lift digest,
lap pass-count and three-ring pins.

## #6076 - the turns read unwinds against the PREVIOUS point

**Chosen:** `side_turns` (the exposed kernel read the closure account
uses) unwinds each point's azimuth against the PREVIOUS point, the
unwrap module's own continuous-track law (`unwrap_near`'s parameter is
`prev`), not against the chain's first azimuth.

**Why:** the review's SHOULD-FIX said the closure tolerance was not
pinned - raising `CLOSURE_TOL_TURNS` 0.05 to 10.0 kept every shipped
test green. Pinning the margin RANGE-wide (0.7/1.4-turn sides, just
inside/outside the margin) caught a deeper defect the review had not
named: the shipped read folded every point into a half turn of the
START azimuth, so a side winding 0.7 turns read -0.30 turns and a
closed one-turn side - the maintainer's whole-loop pick itself - read
0.00. Every whole-loop pick therefore got a false "not a whole number
of turns ... falls back to the lap band" note. No shipped test noticed
because the fixtures' partial arcs wind under half a turn, where both
readings coincide, and the closure notes are notes only - the band's
full wrap comes from the pairing law.

**Considered and dropped:**
- Keeping the against-first read and only pinning its behavior.
  Dropped: it misnames the feature's own flagship case (whole loops)
  as not closing - a wrong record in the program notes, against the
  Prime Directive's "never hide a diagnostic / never state a wrong
  one" spirit.
- Measuring turns from the unwrapped `Unwrapped.th` track. Dropped:
  the read must work on the RAW chain before the kernel normalizes
  (winding reversals, lap), and `Unwrapped` is private to the kernel;
  the inline sequential walk over world points with `unwrap_near` is
  the same law with no new door.

**Cost to change later:** one loop in `side_turns`; the app's
`closure_notes` and the app unit pins (`the_closure_margin_holds_
across_its_range`) and the motion unit pin
(`side_turns_reads_windings_about_the_axis`) read only its exposed
contract: whole turns close either sign, a partial refuses by name
with its own stated winding.

## #6076 - round-2 review (uma-talice, head f53d2af78): the laws move into their own module

The findings were file shape, not behavior (AGENTS.md **400-line files**;
**New tests join a directory suite**). One decision, with the options dropped:

- **New sibling module `crates/motion/src/multiaxis/rotary_flow_pair.rs`**
  holds the pairing helpers (`closed_ring`, `pair_rotation`,
  `rotated_closed`, moved verbatim), the band loop's block extracted as
  `reanchor_pair` (it now carries the note sentence naming the pair by
  guide-chain number), and the `side_turns` read. The band loop keeps an
  eight-line call and the `!lap` guard - the lap's second boundary is
  `lap_of`'s made-up track and `clean` has no entry to index it.
  `rotary_flow_unwrap.rs` returns to main's exact bytes (354 lines, empty
  diff); `rotary_flow.rs` keeps only the call-site wiring. Dropped:
  keeping the helpers in `rotary_flow_unwrap` (427 lines - the BLOCKER)
  and `side_turns` in `rotary_flow.rs` (487 then - the BLOCKER).
- **Tests ride a new sibling file `rotary_flow_pair_tests.rs`** (the
  `side_chains_tests.rs` `#[path]` pattern): both motion pins moved
  verbatim; the fixtures (`ball`, `params`, `mitered_tube`, `wall_helix`)
  are recreated local - test layers keep their fixtures independent.
  `rotary_flow_tests.rs` returns to its reviewed size.
- **The app pins stay top-level as `rotary_flow_sides.rs`** - the rule's
  own route: a new top-level file in `crates/*/tests/` needs a one-line
  reason in the PR body, and the body carries it. There is no rotary-flow
  directory suite to join: the app's whole Rotary Flow family
  (`rotary_flow_band`, `rotary_flow_lap`, `mcp_rotary_flow`) is top-level,
  and a single-purpose directory suite would add another test binary on
  top. The file came under 400 lines (399) by factoring the band width and
  full-wrap assertions - stated byte for byte the same - into one
  documented helper shared by the three pins that owe it.

## #6076 - round-4 review (m3-tnancy, head 553e0682b): the domain reads move to the kernel, the wiring shrinks

Three SHOULD-FIX findings, all file shape and crate placement; no
behavior change (AGENTS.md **400-line files**; **`app` holds the
document**).

- **`closure_notes`, `azimuth_step` and `densify` move to
  `camcraft-motion`** as the new sibling module
  `crates/motion/src/multiaxis/rotary_flow_closure.rs` (with
  `CLOSURE_TOL_TURNS`), next to the `side_turns` read they rest on; they
  read only points and an `Axis`. Bodies moved verbatim. Exported:
  `closure_notes` and `densify_sides` (renamed from `densify`: a bare
  `densify` at `multiaxis` level would read as any kind's). The one
  signature change: `closure_notes` takes the side's name as a
  `Fn(usize) -> String`, because the panel naming (`side_label`) is the
  app's and the UI reads it from there. The app passes `side_label`, so
  the note text is byte for byte the same. Their three unit pins
  (`a_run_inside_the_step_is_left_byte_for_byte`,
  `a_run_wider_than_the_step_is_filled_on_its_edge`,
  `the_closure_margin_holds_across_its_range`) move with them to
  `rotary_flow_closure_tests.rs` (the `#[path]` sibling pattern of
  `rotary_flow_pair_tests.rs`). `join_sides`, `side_chains`,
  `rotary_flow_sides`, `side_label` and `prepare` stay in the app: they
  read the world or name the panel's sides. Dropped: adding them to
  `rotary_flow_pair.rs` (it would pass 300 lines and mix pairing with the
  closure account), and moving `side_label` to the kernel too (it is the
  panel's naming, and the UI already imports it from the app).
- **`rotary_flow.rs` returns to main's length (522).** The band loop's
  whole #6076 wiring is now one line,
  `rotary_flow_pair::second_boundary(lap, k, &tracks, &clean, ...)`, which
  replaces the loop's own `tracks[k + 1].clone()`; the `!lap` guard and
  the `reanchor_pair` call moved behind it. Dropped: splitting
  `rotary_flow.rs` along another seam (a refactor of shipped safety code
  this PR does not need).
- **`generate.rs` grows by 3 lines, not 16** (the round-1 SHOULD-FIX):
  `side_chains::prepare` takes the chains by value and returns them with
  every #6076 note (the sides note first, then the closure notes - the
  order the program always carried), pushed after the kernel's own.

**Cost to change later:** none new; the closure tolerance is still one
constant, now `rotary_flow_closure::CLOSURE_TOL_TURNS`.
