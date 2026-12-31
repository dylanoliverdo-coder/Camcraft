# docs/decisions/10057-parallels-in-an-empty-vise

## #10057 - The jaws of each vise are asked for the bars of parallels too

**What was decided.** A pair of parallels with a bar in the steel of a jaw is a hold on that
vise, whatever the vise holds. #10009 did this for blocks. `seat_check_in_a_jaw` now reads
parallels in the same pass.

- **Each bar is read as a block of its own.** The two bars of a pair are two boxes at their
  drawn places. They go through the reading of #10009 without a change: `shims_between` keeps
  what meets the steel, in the frame of the vise. So a turned, a tilted and an upside down
  vise, soft jaws and the step of a grip jaw need no rule of their own.
- **The words and the depth** are those of a vise that holds the stock: "the parallels 'P'
  stand 11.000 mm in a jaw". The depth is how far the bar reaches past the face of the jaw. It
  can be more than the thickness of the bar. Of the two bars the deeper one is said.
- **One time for each pair.** Where the seat has named the pair in its hold, the new rule adds
  nothing, and the seat still moves the pair out of the jaw.
- **No seat is offered** where the new rule speaks, as for a block. A vise that is the only
  workholding and stands beside the stock has a finding of its own, and that one offered a seat
  while the hold for the steel said that the vise cannot be seated. It offers none now, for
  steel in a jaw and for a block in the bed (a note of the review of #10053). To keep the offer
  and only to write it down was considered and dropped: the two texts on one vise disagree.
- **A piece that the seat has named is found by a field** (`Finding::in_jaw`) and no longer by
  the words of the hold (a note of the same review). A later text that starts with the same
  words cannot silence the hold for the jaw.
- `soft::out_of_place` is split: `soft::deepest` has the numbers, and the words stay. The
  answers of a vise with soft jaws that holds the stock do not change.

**What was considered and dropped.**

- To give the pair to `shims_between` as a pair (the repair that the issue names). Dropped: that
  reading takes the two bars as one span with no end behind the jaw. It holds a pair with a bar
  clear behind each jaw, and it does not see a pair that is wholly in one jaw. With no stock,
  nothing else in the seat check finds these two.
- To hold a pair that runs across the jaws of an empty vise. Dropped: short bars can lie there.
  Bars that reach the steel are held by their depth.

**What changes for a vise that holds the stock.** A pair in a jaw that its seat did not name is
a hold now: a pair that is wholly in the steel of one jaw, and a pair in a vise whose jaws do
not reach the stock. The test `a_vise_does_not_open_over_bars_of_the_user` starts with such a
pair, 13 mm in the moving jaw. The turn of the part is refused there as before, but for the
hold and no longer for the wider opening. A bar that is clear behind that jaw is 60 mm from its
face, and the opening does not get there. To leave such a pair without a hold in a vise with
the stock was considered and dropped: #9721 holds a block there, and the cut is not safer.
