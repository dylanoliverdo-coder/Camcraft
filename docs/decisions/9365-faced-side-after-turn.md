## #9365 - The box over a carried stock ends at a side that a cut made

**What was decided.** A setup that stands a machined stock on its edge judges its
rapids against a box over that stock. The body is read again there, one ray at
each column centre. A face that the earlier setup cut level is a side of the stock
now, and it can stand up to half a cell past the last column with metal. The box
ended there, up to 0.25 mm in the metal in the jobs of the issue. Now each side of
the box moves out to the face that `Body::holding_bounds` (#7396) finds from the
exact record of the cuts (`rest::across::round_rim::cut_side`).

- A side moves by half a cell at most. It never moves in, and it never moves past
  the uncut stock.
- Where the body has no exact record, or only a film stands at the side, the side
  moves by the whole half cell.
- The rule applies when an earlier setup has a cut and one turn of the chain reads
  the body again. That turn does not have to be the last one.
- In a pattern folder the grids of the copies are laid over each other, and that
  grid has no record. But the body of each copy has one. The box holds the metal of
  the common body, and of the copies together.
- Where the uncut stock ends in the last cell of the columns, the exact face can
  stand less than half a cell inside them. Then the side keeps its place.

**Why there.** All laws that read the carried stock get this one box, as for
#9336. The rule stands beside the rim rule of #9336, and the outer one of the two
sides counts.

**The note for a stock that Setup2 declares.** The body can end past the last column
now, so the reach test of `CARRIED_OUTSIDE_DECLARED` reads the last columns out to the
side of the body. Without that, a feed in that metal had the note "clear of every feed
move".

**What was dropped.**

- Half a cell on each side, as the issue proposes. It is never short, but a clear
  rapid up to one cell from the side is refused: 0.75 mm with 12 mm tools.
- `holding_bounds` in place of the box of the columns. It leaves out films and
  columns that are cut through, so the box could get smaller than today.
- The repair in `bounds_in`. It also reads the standing grid of a setup for 'Probe
  work offset', which has no such turn.

**What it costs.**

- Each stored path in a setup with such a chain reads out of date one time. No
  other path does.
- Some ray reads for each side of the box.
- 'Probe work offset' reads the centre of the same box, so its point moves by a
  quarter of a cell at most.

**What it does not cover.**

- A tilted turn. The side of a leaning face can stand between two rows of columns
  (#9351).
- A rib that is thinner than a cell and stands between all the centres. #9373 is
  about such a rib on a stock that is not turned.
- A side with cusps, a ridge or a slope (#9392). Each grid line is read at its centre,
  and the highest place can stand between two lines. A rapid up to 0.2 mm in the
  cusps of a 12 mm ball posts. The box of before was shorter there.
- A clear rapid of an operation in a pattern folder. The law for the copies
  (`rapid_copies`, #9281) held one 1.9 mm clear of the faced side, and it does so
  without this change too. The box itself is exact there, and a unit test pins it.

**To change it later.** Remove `cut_side`, its three calls and its salt.
