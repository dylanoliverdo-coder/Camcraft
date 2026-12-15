## #5817 - the stroke of the three wire EDM machine files

**What was decided.** The three shipped wire EDM files state `stroke` on
X and Y, the full slide length that the public source in each description
gives: `sodick-alc400g.mch` X 400, Y 300; `sodick-aq600l.mch` X 600, Y 400;
`agiecut-classic-2s.mch` X 350, Y 250 (AGIE technical data C2.1). The
wire EDM machine check (`app::machine::wire_edm::check_wire_ops`) now
judges the X/Y span of the lower guide over each set-up against the stated
stroke, with the same `check_span` as the mill check, through the new
`Extent::add_xy` (no tool length; Z is not counted). The centred travel
form (`-L/2..L/2`) of the two Sodick files stays as it is.
`post_engine::shipped_strokes` accepts the centred form for the files in
`CENTRED` (stroke = max - min), and a stroke with no travel for the files
in `STROKE_ONLY`, with the source lengths. The rule that each sourced file
states a stroke on each linear axis now covers X, Y and Z only: the slides
that `check_span` judges.

**Why.** The issue asks that each file states the slide length from a
public source and that the check judges the span. The sources name the
lengths, so the stroke is a fact of each machine whatever the form of its
travel. The Agie file states no X/Y travel because the Agie post refuses
one (`posting_agie.rs`); before this change no check judged the X/Y reach
of an Agie program in CamCraft's machine check. The wire check did not
call `check_span` at all, so a stroke stated without it would claim a
check that does not run.

**Left out, and why.**
- U and V: their travel is the offset of the upper guide from the
  vertical wire (`wire_edm::judge_pose`), centred by meaning, and the lean
  check already judges it. `check_span` judges X, Y and Z only.
- Agie Z (256 mm in the same source): it is the height of the upper head,
  set at the control. A wire program reaches no Z slide position, and a Z
  stroke would ask for a tool length that a wire has not.
- The centred travel of the Sodick X/Y: changing it to `-L..L` would let
  each position reach the full length each way, a looser position check
  on a file whose description tells the user to check the travels. It is
  a different question from the stroke.

**Dropped.** (a) Change the Sodick travel to `-L..L` with the stroke: it
loosens the position check of two shipped files; not needed for the span.
(b) State the strokes as data only, without the wire check: a stated
stroke then judges nothing on the machines that state it. (c) Leave the
three files without a stroke: the sources give the lengths, and the Agie X/Y
reach stays unjudged in the machine check.

**Rework after review (span key).** The span of each set-up is keyed by
the effective setup (`setup::effective`), not by the raw `op.setup`: an
op with no setup and an op of the materialized `Setup1` are one clamping
and post together, so their span is one. The same key now holds in the
three span callers: the wire check, the mill check (`machine::check_ops`)
and the pattern-copy span (`posting_pattern`). Dropped: fix the wire
check only and file the two other callers as a follow-up; the same gap
would then stay open on the mill and the pattern copies. The pinning tests
moved to `crates/app/tests/machine/wire_edm_span.rs` (the directory suite;
`wire_contour.rs` is past 400 lines), with two dies that each fit the
slide and together do not.

**Cost to change later.** One key per axis in three files, one `CENTRED`
and one `STROKE_ONLY` line in the pinning test; the wire check's span is
one loop at the end of `check_wire_ops`.
