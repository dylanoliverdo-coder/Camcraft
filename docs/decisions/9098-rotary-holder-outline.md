## #9098 - Rotary Contour reads the holder by its own outline

**What was decided.**

- The rings of Rotary Contour on a part that is not round keep the bands of
  the tool's own outline off the part. These are the bands that the verify
  sweeps (`multiaxis_deburr_op::steel_bands`, made for Multi-Axis Deburr in
  #5637). Before, the rings read the two cylinders that enclose the outline.
- The margin (0.5 mm), the station check and the check of each radial lift
  do not change.
- A tool with no holder outline gives its two cylinders as bands. Its program
  does not move.
- When no ring is left and one or more stations stopped for the shank or the
  holder, the refusal names that stop first, with the count, the axial
  stations and the other kinds of stop. When no station stopped for them, the
  old text stays.
- A band with a size that is not a number refuses the program. The old code
  left such a cylinder out without a word.

**Why.** `HolderProfile::enclose` makes the whole shank as wide as the holder
when a part of the shank is in the holder. That wide shank starts at the top of
the flutes, where no steel is. It stopped each ring of a job whose holder was
25 mm or more from the part.

**Considered and dropped.**

- A change of `enclose`: many laws read that record, and its rule is that it is
  never smaller than the body. A smaller record is a risk for each of them.
- Only a better message: the refusal itself was false.

**A drawn neck.** The bands also carry a drawn neck of the shank. A neck that
is thinner than the stated shank is now read as thin as it is drawn, as the
verify reads it.

**Cost to change later.** Low: one argument of `rotary_contour_rings`.
`None` gives the enclosing cylinders again.
