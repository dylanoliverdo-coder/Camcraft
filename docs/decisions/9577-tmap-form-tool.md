## #9577 - camcraft-sim check: a T map tool that is no cylinder

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. This is step 3 of #9519.

- **The T map gets the word `form`.** It is an end word, as `flat`, `ball`,
  `corner=` and `point=` are, and a tool has one end. It states a chamfer
  mill with a flat tip, a tapered mill, a T-slot, keyseat or dovetail cutter.
  The diameter is the largest diameter of the tool. The word is the one that
  the issue proposes.
- **The stock check does not cut the stock with a form tool.** All the
  material stays. Each check that reads the stock then has too much material
  and never too little, so a later move can only be reported too much. A
  cylinder of the largest diameter removes too much, and a rapid into the
  material that the real tool leaves was a PASS.
- **The feeds of the tool are NOT JUDGED for the stock check, by NC line**,
  one line for each section of the program. The stock check gives no PASS
  then, and the exit code is not 0. Dropped: a note only. A note does not
  change the exit code, and the result of the run would say that each check
  passed.
- **A form tool that only moves in rapid is judged as before**, with the full
  disc of its largest diameter.
- **A finding stays a FAIL**, also on the rapid that takes a form tool out of
  its own cut. That rapid can be right (a chamfer mill), and it can be a
  collision (a T-slot cutter that goes straight up through the ledge). The
  word does not say which. A note says that the finding can be in material
  that is gone.
- **A stopped spindle:** only the centre of a form tool proves a cut, as for a
  ball. At the rim the shape is not known, and the move is not judged.
- **The playback refuses a form tool by its lines.** It has no shape to cut
  with, and a cylinder would show material gone that stands.
- **A form tool has no edge at its centre unless the caller says so**
  (`center-cut`).
- **Not done here:** the shapes themselves. The stock engine cuts a cone
  already (`SdfTool::Taper`), so the T map can get a taper later (point 2 of
  the issue).
- The reader of the T map is in its own file now (`tmap.rs`), and the sample
  points of a move are too (`samples.rs`): `args.rs` and `stock.rs` were at
  400 lines.
