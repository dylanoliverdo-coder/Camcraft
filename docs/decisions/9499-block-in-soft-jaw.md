# docs/decisions - #9499: a block that stands in a soft jaw holds the post

## #9499 - a block that stands in a soft jaw holds the post

**What was decided.** The soft-jaw seat check judges a block the way it judges
a pair of parallels: `out_of_place` (crates/app/src/seat_check_soft.rs) now
reads the footprint of either kind as `(along, across, Z)` spans in the vise
plan and runs the same soft-jaw face loop for both. A block's box is its
eight corners through its own rotation (`quat_rotate_point` over
`t.steel.at.rot`, then `plan.local`), the pattern `Soft::steel_box` already
uses for a jaw. The
finding text names the kind and the steel: "the block 'B' stands 6.000 mm in
the soft jaw 'J'", and the refusal advises "stand the block between the jaws".

**Why.** A block that stands past the clamping face of a soft jaw gave no
finding at all: the first line of `out_of_place` returned `None` for every
kind but `Kind::Bars`, so the post passed silently while the block steel stood
in the jaw (#9499, Prime Directive: a result that is unsafe must block the
post, never pass silently). The corner span is the true footprint: a 30x8 mm
block turned 90 degrees reaches 17 mm across at its corners while its centre
is quiet, so a centre-only reading would miss the standing part.

**The repair of the two review blockers (#9669), one rule.** Both blockers
were the selection of what to read, one line above the check each of them
never reached. The centre test of `shims::between` dropped a rotated block
whose centre stands past the jaws (its footprint still reaches them), and
the stock test (`held.heights`) dropped a block with no stock over it before
its place was read (the stock ends at the face of the soft jaw, so the
deeper a block stands in it, the sooner it was dropped). One rule closes
both: the place of each block whose footprint meets the jaws is read, and
the stock over it decides only if it carries. `block_spans`
(crates/app/src/seat_check_shims.rs) is the one footprint rule, shared by
the selection and `out_of_place`. A block with no stock over it stays in
the reading and lands in the `spare` of the soft-jaw judge, so `highest`
and `lowest` never let it say the seat (the fault of #9536); the plain-vise
path filters it out of the seat the same way, and reads it for no place.

**The rework of the second review (#9669), one rule again.** The review
measured three faults of the one class the first fix left open: steel that
meets the jaws was not always read by its real corners. One rule closes all
three: steel that meets the jaws is read by its real corners, or refused as
"cannot be judged"; nothing is dropped for a tilt, and nothing is named in
steel it does not touch.

- A block that lies on its side, with no upright plan of its own, is read by
  the box of its eight corners, as `Soft::steel_box` reads a jaw:
  `block_spans` returns the (along, across, Z) spans of all eight corners,
  and `out_of_place` reads the block's Z range from that box instead of
  `at.z` to `at.z + height`. A tilted block that meets jaw steel gets its
  real depth ("stands 16.000 mm in the soft jaw"); one that meets no jaw
  gives no finding. It keeps no feet in the vise plan, so `highest` and
  `lowest` never let it say the seat; the plain-vise path reads a tilted
  block by the same corners (#9674, extended by #9721).
- The along-jaw selection reads the footprint span (`spans[0]` against
  (-0.5 * width, 0.5 * width)), not the centre and the nominal length, in
  `shims::between` and in the `retain` of `soft::shims_between` - the same
  steel is read whichever way its sizes are typed: 80x8 at 0 degrees and
  8x80 at 90 degrees give the same span 45..125 and the same finding.
- The faces of the vise itself count only when the piece meets the vise's
  own jaw in height (`v.at.pos.z` to `v.at.pos.z + jaw_height`): a block
  that stands on top of a soft jaw stands over the vise's jaw too, and names
  no depth in steel it does not touch. Two rows pin it (y = 40 and y = 32):
  no finding, and the post goes through.

**What was considered and dropped.**

- Keeping the Bars-only early return and adding a separate block check:
  dropped, it would duplicate the face loop and let the two readings drift
  apart.
- Reading the block by its centre point only: dropped, it misses the rotated
  footprint above.
- The "a narrower pair" clause: parallels only. It names the width over two
  bars; a block has no pair, and its advice carries no clause.
- Cutting the block footprint to the along range of a jaw before reading its
  across span: the four-corner box of a turned block can reach across a jaw
  at a corner that stands beside the jaw, so the finding can name a depth
  the steel does not touch (measured in the second review of #9669: a 30x8
  block at (32, 15) turned 45 degrees beside a 40 mm soft jaw reads "stands
  6.435 mm in the soft jaw" while its only corner under the jaw width stands
  at y = 7.2 and the jaw starts at y = 22). The reading errs to a refusal,
  the safe side, so the box stands here named as this limit; the cut is
  other work if a false hold is ever reported. **Landed in #9721**: the
  review of that issue measured the same false hold on a plain vise (a
  30 x 8 block turned 45 degrees, 10 mm past the end of the vise, read
  6.435 mm in a jaw where its clipped footprint lies clear of the band), and
  `block_across_within` now cuts the across span to the X range of the vise
  and of each soft jaw before it is read, in `between` and in
  `out_of_place`.
- The Block arm's `jaw` field in seat_check_shims.rs (always 0.0): left
  alone. It reads the bars against the jaws of a plain vise (#9447), and the
  plain-vise path (`seat_check_vise.rs`) is the named limit of this fix: the
  block against the jaws of a plain vise is other work (#9674). Landed: the
  field reads for blocks too, and #9721 extended the reading to the whole
  contact class of the vise.
- Test wiring: the new test file rides the alphabetical root
  (`crates/app/tests/roots/files_a_to_b.rs`, one `#[path]` include) instead of
  its own `[[test]]` entry in Cargo.toml. The roots are the convention of
  #7004 (`autotests = false`); a dedicated target was allowed by the root
  header but adds a second binary to build for one file and splits the a..b
  family. Moving the file later is mechanical either way.
- Refusing a tilted block as "cannot be judged because it is tilted" (the
  second option of the review): dropped. Where the eight corners can be
  read, reading them is stronger than refusing - a real depth names the
  steel and the jaw, a refusal names neither - and the scope test needs the
  corner reading anyway. A tilted block that meets no jaw gives no finding
  under the reading, so the refusal would add nothing but a weaker hold.
- One PR for #9669 and #9674: dropped. The work order says two PRs, not
  one; #9674 keeps its own PR. The cost is named: #9674's branch re-fits
  the rewritten Block arm after this merge (resolve-conflicts, a DELTA
  delta review).

**What it would cost to change later.** The footprint span is one match arm
and the face loop is shared; switching to edge sampling or a convex hull is
local to `out_of_place`. The text form is one `format!`; changing the words
changes the pinning tests in crates/app/tests/block_in_soft_jaw.rs. The
plain-vise limit stood until #9674 landed, and #9721 extended the reading;
whatever this fix does, the two paths now share `block_spans` and
`block_across_within`.