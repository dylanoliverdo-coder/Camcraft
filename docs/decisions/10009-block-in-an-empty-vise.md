# docs/decisions/10009-block-in-an-empty-vise

## #10009 - The jaws of each vise are asked for blocks, not only those of the vise with the stock

**What was decided.** A block that stands in a jaw of a built-in vise is a hold, whatever
the vise holds. Until now only a vise with the stock between its jaws was asked. The seat
check returned before it read a block when the vise was empty.

- **One place.** `seat_check_in_a_jaw::judge` is asked for each vise of a setup, next to the
  bed rule of #9721 and before it. It covers a vise with no stock, a tilted vise, and a
  stock that is absent, that waits for an operation, or that cannot be read.
- **The same reading.** It uses the functions of the vise that holds the stock:
  `soft::shims_between` for the blocks, `Shim::jaw` for a plain jaw and
  `soft::out_of_place` for soft jaws. So the text, the depth and the tolerance are the same.
  Those functions now take the fixtures and an optional stock. With no stock, no block
  carries anything.
- **One time for each block.** Where the seat has named the block in its hold, the new rule
  adds nothing. The answers for a vise that holds the stock do not change.
- **The frame of the vise.** Each piece is read as it stands from the vise. So a tilted, a
  turned and an upside down vise need no rule of their own.
- **The seat.** The words join the hold that the vise has, else they are one of their own.
  This is `seat_check_bed::say`, which the bed rule uses too. No seat is offered, as for a
  vise that holds the stock: first the block, then the height.

**Why the tilted vise and the unread stock are in it.** The issue leaves this open. The steel
of a jaw does not depend on the stock, and the bed rule already covers the two. A block in a
jaw of a tilted vise at the setup's own stock had only a warning. It is a hold now. The
audit of #9721 (finding A) measured a strike in a vise on its side that holds the stock: the
job posted, and it is pinned here.

**What was considered and dropped.**

- To offer the seat when its steps take the block out of the jaw, as the bed rule does.
  Dropped: a vise that goes up to the stock by more than the height of the block has the
  block in its bed after it.
- To read the blocks in `vise_seat::judge` before its early returns. Dropped: it has four of
  them, and a vise beside an unreadable stock does not get there.
- To hold on a depth of its own, from the frame of the vise only. Dropped: two readings of
  one jaw can differ, as #9721 showed for the plain path and the soft path.

**Not repaired here.** Parallels in a jaw of an empty vise are not read. The jaws of a mod
vise have their own issues (#9966, #9984). With soft jaws, a block that leans and reaches
between the jaws is read by its box, as in a vise that holds the stock: it can be held when
it is clear by a little.
