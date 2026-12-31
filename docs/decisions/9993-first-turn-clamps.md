## #9993 - The first turn of a rotary operation is read against the fixtures

**Decided.** The clause of #9914 (the first rapid of a rotary kind, which
takes Z down and turns the rotaries from A0 B0) reads each fixture of the
setup and the machine table too. A strike holds the post, and the finding
names the fixture. It is a finding of its own, beside the one about the part
or the stock.

- The start, the machine, the post and the ways of the axes are those of
  #9914. Thus an axis with no stated rapid rate is read in each order here too.
- The places that the axes can be at are halved until each part is proved
  clear, or until the tool moves less than 0.25 mm in it. A place that touches
  is a strike. A part of less than 0.25 mm that is not proved clear is a strike
  too. A turn that needs more than 65536 parts is refused.
- The tool is the one of the fixture walk: the same cutter, neck, shank, holder
  or modelled body, and the same margin for the smoothing of the control.
- A fixture that rides the part is read in the frame of the part. A fixture
  that stands still (`SetFixtureFixed`), and the machine table, are read in the
  frame of the machine. Under a head that tilts these are the same. Under a
  table the part turns away from the steel (as in #9833 and #9841).
- A rotary that does not state if it turns the part or tilts the head is read
  as each. Clear in the two is clear, a strike in the two is a strike, and
  a different answer in each is refused by name.
- A table that can wrap can go the other way round. That way is read too, and
  the finding says so (as in #9841).
- A fixture that cannot be read on this turn is refused by name, with the
  reason. It never passes. Examples: no body, or a table with its line off the
  work zero.
- A table needs a stated pivot (`wcs_from_pivot`). Without one, steel that
  stands still is refused: the WCS origin does not stand in for the pivot. A
  lone rotary, or one of a pair, that does not state what it turns is refused
  too, for the reason of #9833: the pivot refusal of the post does not see it.
  A line that is stated along -X or -Y is refused, as for #9778, with one
  exception: a lone A. The shipped microARC on the right side states -X, and
  its post negates the words, so the pose gives the sense of the turn.
- A machine with a lone A has no B. A pose under the part (the letters A and
  B180) is read as one turn about X, the short way, for the work and for the
  fixtures. The letters as joints refused each rotary job on a microARC that a
  user's own post writes, because the derived machine table stands still.
- An A/B pair that states nothing (a job saved before #804) and a setup that
  states no pivot: the pair counts as a head, by the decision of #9702. Its
  test (`the_same_saved_job_with_a_clear_clamp_posts`) stays as it is.
- While a fixture is not read, the finding about the work names no height and
  no pose: it could be a height that goes through that fixture.
- The finding names a clearance height only if it is clear of the work and of
  the fixtures. The advice of #9914 for the work obeys the same rule.
- `get_fixture_findings` has the strike too, as a hit of the rapid at move 1,
  or the refusal as a fixture that is not judged. It thus does not say `ok`
  while the post is held.

**Why.** The fixture walk starts move 1 at its own pose. It says nothing about
the turn to that pose. On the measured job, a clamp 40 mm off the end of the
bar was struck 15 mm deep, and the program posted with no finding.

**Considered and dropped.**

- A sample of poses along each order: a thin clamp between two samples passes.
- The turn as moves of the fixture walk: the walk has one path for each move,
  and here the order of the axes is not known.
- The fixtures as triangles of the part in `FirstTurnLaw`: that law permits a
  contact inside the tolerance, and steel has none. It also has one frame only.

**Limits.**

- Where the first rapid is at the clearance height or higher, X and Y go with
  the turn from a place that the job does not know (as in #9914).
- The proof uses the distance function of the fixture walk. Its known defect
  for a leaning tool (#9941) can give a false "clear" here too. PR #9987 repairs
  the function, and this law uses the repair with no change.
- The turn of the other 5-axis kinds is not read here.
- An old A/B pair that is a table in truth, with no stated pivot, is read as a
  head (#9702). A clamp that only the turned table brings to the tool is then
  not seen.

**Cost to change later.** Small: `verify/rotary_first_steel.rs` in `sim`, and
`operation/rotary_first_steel.rs` and `posting_first_turn.rs` in `app`.
