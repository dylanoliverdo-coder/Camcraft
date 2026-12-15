## #6143 - Probe Bore and Boss modes report the X and Y diameter error

**Decided.** The probing `FOUND` record gets an optional size part,
`SIZE <axis> <span µm> <low> <high>` (property `Sizes` of
`onProbeResult`). `post::dump` writes one size for each axis on which
exactly two measuring touches travel in opposite senses: today, X and Y of
Bore and Boss. The size error is `trip[High] - trip[Low] - Span`, where
`Span` is the distance between the two nominal trips. The Tormach post
writes it to `#192` (X) and `#193` (Y), the parameters after the centre
deviations `#190`/`#191`, and reports each with
`(DEBUG, PROBE <axis> DIA ERROR #19n IN|MM)` inside a `#<_task> EQ 1`
block. The other probing posts do not write it yet: #6669 lists them.

**Why.**
- The nominal trips are the ball centre: a ball radius inside each wall of
  a bore, outside each wall of a boss. So the nominal span is
  `D - ball` (bore) or `D + ball` (boss), and the measured span minus the
  nominal span is the measured diameter minus the nominal diameter for
  both. The ball is applied with the correct sign by construction. The
  post needs no mode, no radius and no ball diameter.
- The size is read from the touches, as `Expected` of each axis already
  is. `posting.rs` and `ProbeResult` stay the same, and a stream that has
  no `SIZE` word parses as before.
- `#192`/`#193` follow the existing `#190..` block. The measure-only stop
  text is `(MSG, CHECK PROBE RESULT IN THE DEBUG LINES)` (#6141), and the
  size lines are `DEBUG` lines before that stop, so it covers them.
- On a machine with an inverted axis, `post::invert` mirrors the trips.
  It swaps `Low` and `High` of a size on that axis, so `High` stays the
  plus-side trip and the span stays positive. (No post reads `Sizes` and
  also accepts an inverted axis today; the swap keeps the record true for
  the first one that does.)
- The `#<_task>` guard (#4521) keeps the preview interpreter, which has no
  trips, from showing a report. In the set-offset branch the size lines
  sit in the existing guard with the centre lines, before `G10 L20`.

**Dropped.**
- A tolerance on the diameter. The issue calls it optional. A size outside
  a tolerance does not make the work offset wrong, so it is not a reason
  to stop the program. A later issue can add it.
- Passing the mode, the radius and the ball diameter from the operation to
  the posts. That writes `[#100-#103]+ball-D` in the program, which is
  easier to read, but it needs new fields from `posting.rs` to every post
  and a mode test in each post. The span form gives the same value.
- Reporting the diameter itself (not the error). The issue asks for the
  error against the nominal diameter, as the centre error is reported.

**Cost to change later.** Low. The record is additive. A post that wants
the diameter adds `2 x Radius` to the error; that needs the radius in the
stream.
