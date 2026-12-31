## #9360 - The cutter's rapid law reads the metal that the sliced stock outline misses

**Decided.** The outline of the raw stock is joined from 16 slices. The widest
line of a block that leans, or of a round that lies, is between two slices, so
the outline ends inside the metal (2.65 mm for a block of 60 x 60 on its edge).
Law (d) (`verify/rapids.rs`) read the outline only. Where the outline has no
stock at a sample, the law now reads the facets of the raw stock
(`verify/sliced_stock.rs`): the metal on the vertical line through the sample,
from the tool's surface up to what the cuts before the move left.

- The two rapids of law (d) read it: the lateral one and the one down.
- A stock with one section at each height (`outline_is_exact`: an upright block,
  round or extrusion) has an exact outline. It is not read a second time, and
  its verdicts do not change.
- A stock with a number that is not finite reads as metal.
- A rapid that law (d) names is not named again by law (d4).
- One stamp word (`stamp_9360.rs`): a stored path on a stock that slices can
  miss reads Stale one time.

- The read against the cuts ahead (`prior_reread.rs`) clears a rapid down only
  where its grid can see the metal that this law names. A contact thinner than
  a cell can have no column of the grid, and one cut anywhere on the stock then
  cleared a rapid into uncut metal. Now the raw stock says first what the grid
  can see: a column well under the tool, and the read is as before; a column
  near the rim, and the read is wider by one cell diagonal; no column, and the
  finding stands.

**Why.** The metal on the line is exact for the facets. A hop over the widest
line stays clear, although the block is higher elsewhere. A hop under it is
held: the body of the tool goes through the metal over its tip.

**Dropped.**

- More slices: the error gets smaller and does not go away.
- The union of the slices with the shadow of the whole stock: a hop over the
  widest line is then refused, although it is clear.
- The raster shadow that #9358 adds for the holder: the same refusal, and a cell
  size. This change does not depend on #9358.

**Cost to change later.** Small: one field of `VerifyContext`, one file and one
stamp word. The stamps of three catalog operations are made new for the salt:
"Tilted pocket" of `multiaxis/indexed`, "Bore finish" of `turning/bushing` and
"Taper finish" of `turning/taper-finish`. Their paths and programs do not
change. #9358 has its own test for a stock with one section
(`prism_stock.rs`). When the two are on `main`, one of the two can go.

**Known limits.**

- A rapid down at the edge of such a stock, into a channel that a cut ahead
  opened there, can be refused when the channel is less than one cell diagonal
  wider than the tool on each side. It is refused only where the contact with
  the raw stock is about one cell or less. The refusal is on the safe side.
- The distance between two samples of law (d) is as before.
- This reading takes a lying round to its mesh. A declared bar is read to its true
  round by #9335, beside this reading: a rapid that one of the two holds is held.
- A rapid with a leaning tool that this law holds can be cleared by the second
  read in `rapids_posed`, which reads the axis of the tool only (#9395).
- A lateral rapid of a kind that is not read again against the program before
  it can be refused in this metal, although an earlier operation cut it. It is
  so inside the outline already.
- On a box that leans, this is so for each kind, an upright Drill too: such a
  box has no simulation grid, so no operation ahead can clear this metal. The
  refusal is visible and on the safe side.
