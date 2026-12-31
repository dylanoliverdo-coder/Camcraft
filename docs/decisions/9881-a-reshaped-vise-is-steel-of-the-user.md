## #9881 - A jaw that took the place of a vise is no vise, and a paste reads the shapes

**Decided (1).** The review laws of `turn_places` read a body as a vise of CamCraft only
while its mesh is the one that its sizes make (`vise_print::built_in`). `UpdateModel` over a
built-in vise leaves the sizes on the body, and so does a project that was saved after it.
Before, the next move of such a jaw into a casting or out of it was silent, and the old
program posted.

**How.** One check, in `bodies::is_workholding`. Each law that asks "is this a vise or a
plate that CamCraft made" goes through it: the casting, the box stock, the paste, the
pattern folders and the new version.

**Why there, and not in `UpdateModel` only.** A command that drops the sizes (the open PR
#9657 for #9604) helps a new import. A saved project keeps the old sizes, and only a check
of the mesh finds them.

**A plate is read as before.** `UpdateModel` and `ImportFixture` take the grid of a plate
away with its mesh, so no old marker stays.

**One question too many is possible.** `SetVise` on such a jaw puts a real vise in its
place. The old jaw was steel of the user, so the step can ask for a review in a casting.

**Decided (2), by the coordinator on the issue.** A paste compares the shape of each body
too, and not only its name and its place (`Lay::has_shape_of_copy`). A jaw that gets a new
version between the copy and the paste asks, when it is under the operation at the copy or
at the paste. That is the law of the live operation (#9842).

This part went into #9862 first. Here its rows also have a jaw that was a vise before the
copy, and a casting.

**The same shape again asks nothing,** also when an import takes the marker of a plate away
(a note of the pre-read of #9862). The body can be the part from then on, but its solid and
its place do not change, so the places of the operation stay correct. An import of the same
shape that also gives the body another fixture tag is different: it asks (#10060).

**Decided (3), #10015 and #10018, by the coordinator on the PR.** The solid of a fixture
that comes into a stock asks each operation that cuts that stock, as a move of the fixture
to that place does (`castings::cuts_solid`):
- An operation with typed heights and no stored place asks too. Before, only an operation
  that stores a place asked at a new version.
- An import that gives a body with no tag a new shape and the tag in one step reads the
  shape where a fixture stands. No setup turns a fixture. Before, a turned setup read it at
  the turned place only.
- An import of a jaw that was not in the document asks too, with the note of a move: it is
  no new version.

**What stays silent, and why.**
- A new version of a part with no tag asks no operation with typed heights, as before
  (#8811). The gouge check reads such a body.
- An operation with typed heights on the fixture itself, or on a stock that is made from it,
  reads the new shape at its next generation, as it does for each other part.
- A jaw that CamCraft makes itself (`PlaceModVisePair` and the other insert commands) asks
  nothing when it is inserted into a stock. The issues do not name it, and it was not run.

**Dropped.**
- To refuse the import over a body with no tag ("mark it as a fixture first"), the other
  answer that #10015 permits. The note holds the post in the same way, and the user has one
  step less.
- To repair the sizes at the load of a project: that changes the file of the user for a
  mark that other readers check already.
- To read `Shapes::first_body` with the own stock too (a note of the review of #9801). The
  two readings differ for an operation on a DXF profile only, and there the drawing itself
  is in the list. So the list of the copy is never empty, and no question can be lost.

**Cost.** The mesh of a vise is made again at each check. A copy keeps one number more for
each body; the number is stored with the body, so it is not made again.

**Cost to change later.** Small: one function, and one field of `Lay`.
