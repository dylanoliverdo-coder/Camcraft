## #3527 - Face with 'Do not touch': what a hole lift is, and the keep-out under a turned WCS

**What was decided.**

1. The note "facing rows lifted over the region's holes" is written only
   when a hole caused a lift. A lift has a hole as its cause when the rows
   before the keep-out (the pieces around the bridged holes alone) already
   ask for it at that place: two pieces of one row with a hole between
   them, or a row-end step that a hole took. A lift that only the keep-out
   asks for does not write the note. The 'Do not touch' note tells of it.
2. A level whose first rows are inside the keep-out is entered one time,
   at its first piece. The link does nothing when the path already stands
   at its target.
3. Under a WCS turned about Z, the keep-out of a Face is carried into the
   frame that the facer works in (`W_gen`). The pin of item 2 of the issue
   found that it was not: the rows were cut short at the wrong place and
   ran through the protected item. The path was not posted (the
   independent check found the hit and blocked the post), but the Face
   was not usable in a turned setup.

**Why.** Item 5 of the issue asks that the note stays silent "when only
the keep-out caused the lift". The cause is read at each lift, so a path
that lifts for a hole in one row and for a keep-out in a different row
keeps the note. A Face with no protected item takes the same decisions as
before, at each lift, so its notes and its moves do not change. Item 3
is in this PR because the pin that the issue asks for cannot be green
without it, and the fix is one transform that 3D Finish already uses for
its own keep-out.

**Considered and dropped.**
- One dry run of the rows without the keep-out, and the note when that
  run lifts at all. A keep-out that removes the rows beside the hole
  would then still write the note, with no lift over a hole in the path.
- The note when the link passes over a hole, whatever its cause. A row
  end that the keep-out took, with a hole under the link, would write
  the note. The issue asks for the cause.
- A known-fail pin for the turned setup and a new issue for the fix. The
  fix is small and the pin proves it, so the pin and the fix stay
  together.

**Cost to change later.** Low. The two reads are `face_holes::parts` and
`face_holes::takes_step` (motion), and the transform is
`WcsYaw::enter_region` (app). The pins are in
`crates/motion/tests/machining2d/face_keep_swept.rs` and
`crates/app/tests/do_not_touch_face.rs`.

**Not decided here.** The other 2D kinds that take 'Do not touch'
(Pocket, Contour, Adaptive, Engrave, Trace, Slot) were not read under a
turned WCS in this PR.
