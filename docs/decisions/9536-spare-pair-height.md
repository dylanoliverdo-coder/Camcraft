## #9536 - A pair of parallels carries the part only where its own bars stand under it

**Decided:** The seat reads a pair of parallels by its own two bars, where they stand: its place across the jaws, its own distance, and its turn. A pair with no stock over a bar is spare. Its height says nothing of the seat. The highest pair or block that carries gives the seat, as before.

**Why:** Each pair in the vise counted as a carrier. Thus a higher spare pair beside the part gave a false hold, and `Seat fixture` then put the vise too low. The first repair read the pair at the faces of the jaws. That is not the place of the bars. A pair under a narrow part of the stock was taken for a spare one, and its wrong height was not said.

**The choices:**

- **One rule for each carrier.** `Shim::carries` (#9669, #9721) already decides for a block. A pair answers the same question now, and `shims::highest` did not change its filter. The centre rule of #9669 stays for the hold facts of a block. The rule for the pair is in `seat_check_bars.rs`.
- **One bar is sufficient.** A part can lie on one bar and on the vise. Where stock is over one bar only, the pair carries.
- **In doubt it carries.** A tilted pair has no bars in the plane of the vise, so it carries. A cut stock is known to one cell, so a bar within one cell of it carries. A carrier too many can give a hold. A carrier too few can hide one.
- **A spare pair is still read.** Off the floor of the vise, in a jaw, across the jaws: these are said as before. `Seat fixture` moves the pair together with the vise. Only a pair past the end of the vise with no stock over it says nothing of its floor, as before.
- **A pair that the seat moves is read where it goes too.** When the jaws do not touch the stock, they close, and the pair moves with them. The offered seat reads that place also. There is a finding in this case already, so this rule changes the offered seat only.

**Measured:** 4,000 random jobs, main against this change, with a judge that reads the printed sizes only and shares no code with the check. 143 false holds are gone, and each one is a right job. No job that main holds and that is wrong is posted. No pair that carries is taken for a spare one. 6 jobs are new holds: the part lies on nothing, and main posts them.

**Known, not changed:** A higher pair or block that stands under a raised part of the stock, with a gap over it, still gives the seat. The part lies on the lower pair, so the hold is false. Main has the same hold: 18 of the 4,000 jobs, on the two sides. In the four vises that were tried, no post came out after `Seat fixture`. It is #10406.

**Dropped:** the faces of the soft jaws as the place of the bars; a second function `highest_where` beside `highest`; no seat at all while a higher spare pair is in the vise (the setup is right, and the refusal would be false).

**Cost to change later:** low. The place of the bars is one function, and the seat asks it in one place.
