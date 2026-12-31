## #9581 - A rapid down is cleared by a proof on the moves ahead, not by the cells under the tool

**Decided.** The rapid law reads the raw stock. A rapid down that it names is then
read against the cuts before it. That read took the cells of the sure grid whose
centre is under the tool. A contact thinner than about half a cell has no such
cell, so a cut anywhere on the stock cleared a rapid into an uncut side, or into
the wall of a channel (0.45 mm deep with a mill of 20 mm).

Now the footprint of the tool, less the gouge tolerance, is divided into squares
(`verify/dive_proof.rs`). A square is proved when it is out of the footprint, when
no facet of the raw stock is over the tip in it, when it is a cell of the sure
grid that a cut lowered, or when one move takes all of it, or all the metal in it
(`stock_sim/sure_cover.rs`). Each other square is divided into four, down to 5
micrometres or less. A square that is not proved there keeps the finding.

- One read is used for each stock. The three reads of a round (#9289), a lying bar
  (#9335) and a sliced stock (#9360) did the same task with a wider look at the
  same grid, and they are removed.
- The plan of the stock ahead keeps the moves of all operations ahead, not only
  of those after the grid in the store. If not, the answer changes with the
  store. Plans that live at the same time share one copy of a path.
- The cuts of the operation itself before the rapid count too, for a flat, a bull
  nose and a ball mill and a flat drill. The kind of the tool decides. The
  verifier reads a thread mill, a reamer with a lead and a center drill as a
  plain cylinder, so its cutter is not used for this.
- **A mesh that does not meet bit for bit** (a T-junction, or a corner that is
  0.00001 mm off, as an STL file can have). The proof needs a closed surface.
  The law of the post calls a gap up to 0.001 mm no gap, so the proof asks the
  same function (`open_at`) with the same number. Where that calls the mesh
  closed, the proof reads the mesh with its gaps closed (`healed`), and the
  facets of the stock beside it. The healed surface is closed, so a square with
  no facet of it over the tip has no metal over the tip. The facets of the stock
  stay in the read, so no contact with one of them is lost.
- One stamp word (`stamp_9581.rs`): a stored path with a cut ahead, and with its
  lowest tip under the top of the stock, reads Stale one time.
- **Saved examples.** 23 stamps in 13 example projects are renewed, and two pinned
  stamps in one test. For each example the old stamp is the digest without this
  salt, so nothing else changed. Each one generates again with the same moves and
  the same findings.

**Why.** The grid has one height for each cell, so 0.05 mm in the wall and 0.05 mm
clear of it can give the same cells. Only the moves have the place of the wall.
The read clears only what it proves: an error of it is a rapid that is held.

**Dropped.**

- A wider read of the grid: it holds a rapid down an open channel.
- The read of #9360 for an upright model also: it does not see a wall that a cut
  ahead left (#9581), nor one ridge beside a cut ridge (#9592).
- A smaller cell: the error gets smaller and does not go away, and each grid
  costs more.

**Cost to change later.** Small: two files, one call in `prior_reread.rs` and one
stamp word.

**Known limits.**

- A raw stock whose mesh is open has no inside. Its metal is then everywhere, so
  a rapid down is clear only where cuts prove it. "Open" is what the law of the
  post calls open (`setup_stock_open`), and that law refuses the program by name.
- A rapid that needs more than 2^19 squares keeps its finding.
- A cut on an arc in a vertical plane, a rotary move and a move with a leaning
  tool prove nothing here. The grid still speaks for its cells.
- The second read of a lateral rapid (`acquit_traverses_by_prior`) and those of a
  feed plunge read the cells as before. This change did not look at them.
