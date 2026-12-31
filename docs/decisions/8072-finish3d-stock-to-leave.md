## #8072 - 3D Finish stock to leave: plan the grown ball, judge the grown part

**Decided.** 3D Finish takes `stock_to_leave` (mm, 0 by default). With a
ball-nose the pass keeps that much on the model along the surface normal.
This PR has the field, the path, the verdict and MCP. The row on the 3D
Finish page is a later PR. The note on narrow ground is the last section.

**Why.** A semi-finish leaves an even skin for the finish behind it, and a
finish can leave stock to sand or polish away. Until now 3D Finish could
only cut to the model.

- **One planning frame.** A ball of radius `r + s` concentric with the real
  ball is the set of points within `s` of it. So
  `motion::finishing3d::Leave` plans the whole run for the grown ball, with
  each height `s` lower, and lifts the finished path by `s`. Every pattern,
  the area clip, the links and hops, the ramps, the boundary pass and the
  picked start and exit read that one frame. A concave corner tighter than
  `r + s` keeps more than `s`, never less.
- **The real ball's cusp.** The planning tolerance is `tol * r / (r + s)`,
  so the spacing laws, which read `r * tol`, give the real ball's spacing.
  The scallop ceiling is asked of the real ball before it grows. This is
  the reading of #7409 for the rotary kinds.
- **The verdict.** Law (f) judges the part grown by the allowance, with
  #7409's scan (`stock_sim::scan_leave`) and its field
  (`VerifyContext::ball_leave`). `verify::finish_ball_leave` says when. The
  rest and the scallop stay the real ball's. A pattern copy is judged the
  same way at its own place.
- **What no upright ball can reach is named, not held (#7588).** The rule of
  the bare finish holds with an allowance. Its proof covers each point of
  the column between a hidden top and its roof, so the stock over the
  allowance there is out of reach too. It reads the real ball, not the grown
  one.
- **A cut into the allowance holds the post.** Past the tolerance it is an
  envelope gouge, as on the rotary kinds. See the open question below.
- **Ball-nose only.** A flat end mill or bull-nose grown by `s` is another
  bull-nose, and their Waterline planner is not shown to cut that. Every
  other cutter refuses a value that is not 0 by name: where the operation is
  made, edited or re-tooled, in the tool problem that the post reads, and at
  generation.
- **0 is bit for bit.** `Leave` is the identity at 0, the project file does
  not write the key, and the stamp gets no bytes. A negative or non-finite
  value is refused by name.
- **Conservative at the links.** The links read the real prior stock against
  the planned path, which is `s` lower than the posted one. So a link may
  hop where it could have fed. It never does the reverse, and verify judges
  the posted path.

**Open for the maintainers.** Is a cut into the allowance a hold or an
advisory? This PR takes the stricter reading. A test cuts 0.2 mm into a
0.3 mm allowance and still clears the model by 0.1 mm: that is held. An
advisory would let it post, and the next operation would plan on stock that
is not there.

**Dropped.**
- Raising the tip by `s`: on ground of slope `a` that leaves `s cos a`, and
  nothing on a wall. A test pins that this fails.
- Moving the mesh along its vertex normals: not exact at creases.
- A verify field of its own: `ball_leave` already has the meaning.
- Letting the program check accept what a finish cuts inside its own
  tolerance. That loosens a safety verdict and is not proposed here.

**Cost to change later.** Low. `finishing3d/leave.rs` holds the planning law
and `finish_ball_leave` the verdict's. An advisory would be one branch in
law (f).

## #8072 - the note on narrow ground

**Decided.** A 3D Finish that leaves stock names one place where the ball of
the tool goes in and the ball with that stock around it does not: of the
places that it read, the one where the pass stays farthest off the model. It is a note
of the operation: it changes no move, no verdict and no posted line.

> 3D Finish: narrow ground keeps more than the 0.300 mm stock to leave - the
> tool's ball fits at X-8.62 Y-0.12 Z8.00 (mm, model coordinates; one of the
> places that keep as much), but not with that stock around it: this pass
> stays 6.983 mm off the model there

**Why a note.** On such ground the pass keeps more than the allowance. That
is not a gouge, and `verify` says nothing: the ball never came near it. The
next finish pass meets the full amount, so the user must know it. A hold
would refuse a correct semi-finish.

- **Where the ball itself fits.** A place is named when the ball touches the
  model there, the pattern cuts ground of that slope, the ball grown by the
  allowance cannot come as near, and the finished path does leave more. All
  four are read. Ground that is too narrow for the ball itself, or that the
  area, the top or the bottom keeps the tool from, is not named.
- **Only the ball is read.** "Fits" is said of the ball. The shank and the
  holder are not read: in a slot that is deeper than the flutes, or narrower
  than the shank, the note can name a place that the whole tool does not
  reach. The note says "the tool's ball" for that reason. The pass itself
  keeps its own checks of shank and holder; the note changes none of them.
- **A lid is no ground.** With "Fill openings" the pass is cut on the model
  with lids over its openings, and the ball of the reading stands on a lid as
  the pass does. A point of a lid is not named: the reading gets the model's
  own facets too, and a place that is not on one of them is dropped. Where
  the ball on a lid also touches a wall of the model, that point of the wall
  can be named.
- **An allowance that prints as zero gives no note.** The note prints the
  allowance to 0.001 mm. Under 0.0005 mm it would read "more than the 0.000
  mm stock to leave", so the reading returns nothing. 0.0005 mm is the first
  value that is read.
- **The pass need not stand over the place.** A slot that the grown ball
  cannot enter is the very case, and the pass stays out of it. The first
  version asked for a ball of the pass over the place and so named a lesser
  place on the slot's wall, or nothing.
- **The gate is a square corner.** In a corner of three square faces the
  allowance `s` moves the touch points so that up to `s^2 / (r + s)` more
  stays, at any part. That much and the tolerance are not named, or each box
  would get the note.
- **Walls with draft.** The ball is set down from each column and then slides
  down the model to where it rests. Between leaning walls that is the wedge
  point, wherever the lattice falls. A push out of one wall at a time needs
  thousands of steps between walls that lean 1 or 2 degrees, so a push solves
  the last three facets together.
- **The grown ball is searched twice.** First by push-out, which is cheap
  and is asked for each place that could change the answer. One such search
  finds the rest nearest to its start, not to the place. The grown ball
  starts toward the real ball's centre, straight up and along each facet of
  the place, and is aimed at the place again from each rest. Then the
  nearest rest walks toward the place in short steps, each one pushed out
  again. The pins need the first start, the aim from each rest and the walk;
  no pin of ours needs the other starts, and they stay as a cheap second way.
- **Then a plain search, before the place is named.** The push-out search
  stopped 0.02 to 0.03 mm short of the gate in 3 of 614 notes of the second
  review. So the place that would be named is asked once more: the grown
  ball is dropped down each column of a square about the place, five times,
  each time closer about the best stand. If a stand comes within the gate,
  the place is not named, nor is any other place within the gate of that
  stand, and the next place is asked; after 32 such stands the reading gives
  no note. The 32 is a guard of the loop and no rule: the most that 4,080
  jobs of the third review asked is 22. The statement of the note is
  therefore: two searches found no stand of the grown ball within the gate
  of the place. The plain search reads stands 0.09 mm apart at first for a
  6 mm ball, so a narrower way in can still be missed. It keeps to the area
  and to the bottom, as the first search does.
- **The plain search reads only what can change its answer.** A stand that
  is farther off in plan than the least gap so far is not read. In a drop, a
  facet whose box is farther than the ball's radius in plan is not met, and
  one whose highest point holds the ball no higher than it already stands
  adds nothing: both are left out. The rows of a square are read as parts.
  The answer is the same: the least gap, at the first stand that has it. A
  pin compares the drop and the search with a plain drop and search over
  every facet and stand.
- **The amount is this pass's.** It is the distance from the place to the
  nearest ball of this pass, read exactly. It stays only where no earlier
  operation took more: a smaller tool before this pass can have cleaned the
  place. So the text says how far this pass stays off the model.
- **Places that keep the same.** In a straight slot each point of the floor
  keeps the same. The first one read is named, and the note says "one of the
  places that keep as much".
- **Units and coordinates.** Each length is in the document's unit, and the
  unit is named. A coordinate that rounds to zero is printed with no sign.
  The place is in model coordinates, those of the path before the work
  offset is taken off at the post. An operation planned in a turned
  frame (a tilted plane, a work offset rotated about Z) gives the place in
  that frame, and the note says "the turned frame of this operation".
- **Four patterns are silent.** Flat, Pencil, Corner and Project cut chosen
  ground only. Waterline and Morph answer for steep ground only. Geodesic
  answers for all ground: its rings go down walls and it does not read the
  wall-ring switch.
- **Read on a lattice, from above.** Columns stand a quarter of the ball
  radius apart, and wider on a part of more than 250,000 columns, under the
  extent of the pass plus the ball radius. The note gives a place that was
  read. It does not say that no other place exists or that no place keeps
  more, and a pocket under an overhang is not read. On the jobs of the
  second and the third review with no filled opening, the amount named was
  0.65 to 1.00 of the most that the review's own check found on the part
  (the lowest: 1.327 of 2.043 mm), and under 0.95 in 23 of 928 jobs.
- **No note is no proof.** A tight place between two columns of the lattice
  is missed, and so no note does not say that the part has no tight place.
  On the 1840 own jobs of the second review, its check found a tight place
  where no note came in 4 jobs with no filled opening: 3 at the second head
  already (a slot under an inch document, two slots with draft), and 1 more
  now, two round bosses, where the plain search reaches each place that was
  read and the tight ground, 0.2 mm wide, lies between two columns. In 4
  more jobs with filled openings the place of the check lies on a lid.
- **Saved projects.** The note is made when the operation is generated. A
  project saved before this change shows it only after the operation is
  generated again.
- **Cancel.** The reading asks for a cancel before each column, before each
  row of 81 stands of the plain search, and once more before it names a
  place. A cancelled reading ends as cancelled and names no place. Until
  the third review the plain search asked for none: on a mesh of 1.4 million
  facets a cancel during it was answered after minutes, and the reading
  still named its place.

**Cost.** The reading runs only with a stock to leave. It builds the
facet grid of the grown ball once and reads each column of the lattice
against the pass first, so most columns cost one look at the grid of the
pass. Only a column that the pass stays off sets the ball down, and only a
place that can change the answer asks for the grown ball. The times on
large meshes are in the pull request.

**Dropped.**
- Naming what the allowance adds to a corner that the tool does not clean
  either. The first version did that. On a rippled relief it named a place
  where a pass with no allowance leaves the same stock.
- The claim that a pass with no allowance would clean the place. The raster
  itself can step over narrow ground that the ball fits (#8061). The note
  says only that the tool fits, and how far this pass stays off.
- A new `verify` warning: it is a statement on the plan, not on safety, and
  each reader of warnings would have to know it.
- Naming each point where the grown ball does not touch the model: each
  inside corner has such points.
- The claim "the worst place". The lattice and the search from above can
  miss a place that keeps more.

**Cost to change later.** Low. `finishing3d/leave_tight.rs` holds the
reading, `leave_tight_pass.rs` the pass and the lattice, `leave_tight_step.rs`
the push, `leave_tight_plain.rs` the plain search and the lid rule, and
`operation/finish3d_tool.rs` the text, with one call in the 3D Finish
generator.
