## #9842 - A new version of a body that comes into a casting asks

**Decided.** A new version of a body asks each operation that cuts a stock made from
another model (a casting), when the old shape **or** the new shape is in that stock. A
stock that a turned setup takes from another setup is read in the same way. Before, only
the old shape was read, and the old program posted with no note.

**How.** The laws of `turn_places::castings` read a body before and after a change. The
change was a move only. Now it can also be a new shape (`in_block::Moved::Shape`), so a
move and a new version go through one law.

**One case more than the issue asks.** A body with no tag had the same gap
(`bodies::places_from`). It can be the part in the casting, and its move to that place
asks. So its new version asks too.

**A vise or a plate that is replaced by a jaw asks too** (decision of the
coordinator on the PR, after the pre-reads). CamCraft reads its own vise or plate as no part, and the
world has that marker still when the update is made. An import over it brings steel of the
user, so the new shape is read as that of each other fixture (`turn_places::replaced_on`).
The old shape is still no part, and the pattern folders do not ask: none was made for it.
An edit that CamCraft makes itself (`SetVise`, `SetPlate`) asks nothing, as before: the
body is a vise or a plate after it, and its move into the casting asks nothing either.

**A jaw block that gets a new shape and a new place in one command** (`RefitModVise`,
`SetModJaw`; decision of the coordinator on the PR). The update read the new shape at the
old place, and the move read the old shape at the new place. Now the new shape is read at
the new place too (`turn_places::placed_at`). The two older reads stay, so such an edit
can ask one time too many. It is never silent when the jaw comes into the casting.

**A paste reads the shapes too** (decision of the coordinator, after the review of #9801).
A paste compares the shape of each body with the one at the copy, and not only its name
and its place (`Lay::has_shape_of_copy`). A jaw that gets a new version between the copy
and the paste asks, when it is under the operation at the copy or at the paste. `Lay` is
in its own file now (`turn_places/lay.rs`): `bodies.rs` was at the limit of 400 lines.

**Dropped.**
- To read the notes after the update is in the world: the command makes its undo step
  before that, and the old shape would be lost then.
- To read `Shapes::first_body` with the own stock too (a note of the review of #9801). The
  two readings differ for an operation on a DXF profile only, and there the drawing itself
  is in the list. So the list of the copy is never empty, and no question can be lost.

**Cost.** One more test of a solid against each casting, at the import of a new version. A
copy keeps one number more for each body; the number is stored with the body, so it is not
made again.

**Cost to change later.** Small: `asked_by` gives the new shape to three calls.
