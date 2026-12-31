## #9034 - a fixture drawn in the part or in the uncut stock holds the post

**What was decided.**

1. The overlap test of a fixture and a body reads the crossings of their
   facets, not only the centre of each facet. Where two facets cross, a
   point under both of them must be in both bodies and clear of each
   surface. The old test at the centres stays, so nothing that it found is
   lost. The winding of the facets is not trusted: one imported fixture can
   hold bodies that wind in different ways. The point is sought on each side
   of the two facets. A sample at a centre counts only when it is in both
   bodies, or when the two sides of its facet are in the other body.
2. A move that puts steel in the work still warns and lands (#582). The
   post is refused, with the gate kind `fixture_in_work`.
3. Only the program that posts counts: a suppressed operation cuts
   nothing, a setup with only suppressed operations is not judged, and a
   probe cuts nothing. The own stock of a setup holds the post while no
   operation of an earlier setup in that hold can cut. After such an
   operation, a clamp on a cut face is in the declared block and clear of
   the real material. Thus a fixture in that block is not refused, but the
   gate names the pair in its "not judged" line. No pair that overlaps is
   left out. A stock that a setup takes over stays with `fixture_carried`.
4. The part is judged in each setup that has operations in the program, if
   it shares space with the stock box of that setup or an operation of the
   setup machines it. A model that the user
   marked as raw stock only is not a part (#1094): a jaw may stand where an
   earlier setup cut the casting away.
5. A known import error of one of the two bodies, and the chord error of a
   fixture that we draw from a profile, add to the contact allowance of
   0.05 mm. An error that nobody knows adds nothing. An overlap that only
   this allowance excuses is named in the "not judged" line.
   A facet sample stands a fixed 1e-4 mm short of the depth (#9137,
   #9324): a shim exactly the allowance thick that only touches put the
   sample on the shared face, which reads as inside. The tie is fixed and
   not smaller because an STL file keeps f32 corners: an imported shim's
   faces are off by up to 3.1e-5 mm each below 1024 mm, and a tie of 1e-6
   mm still refused a touching shim at Z 32.3. Thus a body of exactly the
   allowance thickness sunk by less than the tie (1e-4 mm) reads as
   touching; the same shim 2e-4 mm or 0.001 mm in is refused. A body
   thicker than the allowance is now refused from an overlap of 0.05 -
   1e-4 = 0.0499 mm on (before #9137: from 0.05 mm). The margin is proven
   to 1024 mm from the origin for an imported shim and to 100 m for any
   mesh (the float pad, 1e-9 of the largest coordinate); past that, the
   reading errs to refusing.
   A built-in chuck gets no allowance. This check reads it with the flats of
   its bore on the circle, not inside it. A chuck that was fitted to a bar
   closed on the box of a polygon with 32 sides, up to 0.48 % smaller than
   the bar: it is read closed on the true diameter of the bar. The drawing,
   the warning at a move and all tool checks keep the full steel.
6. There is no word that confirms the overlap and lets the job post. A user
   whose vise is drawn closed on a nominal part, so that a jaw goes into it
   by more than the allowance, opens the jaw or moves the fixture to where
   it stands on the machine. An own stock is the user's word for the seat
   (`seat_check`), not for steel in the material.
7. A fixture or a body that is not a closed mesh cannot be judged. If its
   box overlaps the other box, the gate says that the pair is not judged.
   A known import error does not change that: the boxes are compared with
   the contact allowance of 0.05 mm only. This does not hold the post: an imported vise is often an open mesh, and
   each toolpath is still judged against its box.
   A surface that is drawn on both sides (each facet a second time in the
   other winding) pairs its edges but has nothing inside. It is named in the
   same way. The shared face of two bodies that touch is not such a surface:
   there is material on its two sides.

**Why.** The Prime Directive says that a result that a check finds unsafe
must block the post. #582 chose a warning because the gate still judges
each toolpath against the steel. That reason fails here: steel that is
drawn 7 mm down in the stock is 7 mm higher on the machine, so each verdict
read it in the wrong place. The clause for carried stock (#321,
`fixture_carried`) is a refusal already, and #8305 holds steel in the stock
whatever else carries the part.

**What was dropped.**

- A refusal of the move: a user drags a fixture through the work on the way
  to its place.
- A warning at the post only: the issue is about a job that posts with
  nobody told.
- More sample points on each facet: each number of points has a bar that is
  between them.
- An allowance for the facets of a cylinder stock: 0.48 mm at a bar of
  200 mm, also for a strap on its flat end. The strap would then be missed.
- One winding sign for each fixture, from its volume: a body that winds the
  other way than the rest was missed in the work and refused on it. One sign
  for each connected surface: the wall of a cavity winds the other way with
  good reason.
- To drop the second copy of a doubled facet and judge the rest: it would
  open two bodies that share a face.
- A refusal in a block that an earlier setup cut: each correct clamp on a
  machined face would hold the post.

**Limits.**

- An open mesh has no inside, so an overlap with it is named and not held.
- Where two bodies of one fixture overlap each other and wind in different
  ways, the space that they share reads as empty. Work that is wholly in that
  space is missed.
- Two curved faces that overlap by little more than 0.05 mm on a large
  radius can stay unseen.
- The tip of a sharp wedge is found only from some more depth on: a tip of
  10 degrees from about 0.3 mm (by calculation).
- The copies of a pattern folder: a fixture is not compared with the
  shifted part or stock. A copy can be a second blank or the same plate, and
  the program does not know which (#3013).
- After a setup in the same hold that can cut, the stock that is left is
  named as not judged, also when that setup only cut air.
- A jaw or a collet that is up to 0.48 % smaller than a cylinder stock is
  read as fitted to it: 0.29 mm on the radius of a bar of 120 mm.
- A bar that is an imported mesh with few sides, turned about its axis, can
  still read as sunk into the chuck that was fitted to it. Then give the
  chuck the true diameter of the bar.

**Cost to change.** Small. The refusal is one line in `posting.rs`, and
the rules for what is judged are in `fixture_in_work.rs`.
