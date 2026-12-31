## #9631 - a new turning operation takes the feed per turn of its insert

**Decided.** The start feeds of a new turning operation are (feed per turn of
the insert) x (the speed that the operation commands), and half of it for the
plunge, the share that "Suggested" has. The lathe posts divide by that same
speed, so F is the number that the insert states, with G96 and with G97. The
kinds: Facing, Profile Rough, Profile Finish, Groove Rough, Groove Finish, Part,
Threading, Chamfer, Taper, Multi-Pass, Form and Bore. The passes of a thread run
at its lead; only its infeed has the plunge feed.

- **What an insert states.** Its turning data (feed per revolution). A tool
  without them states a feed in mm/min and a speed: the pair of the row in force
  gives the feed per turn. A row that names the material can lower the turning
  data, and it cannot raise it.
- **The speed is the one that is commanded**, not the one that a maximum of the
  machine, the chuck or the tool leaves. With a lower one the F would go up.
- **This change only lowers a feed.** Each start feed is at most the fixed one of
  before, 1200 and 300. So no program can feed faster than before it, also with a
  number that the insert states wrongly high.
- **Each stated feed above zero counts**, also a very small one. A post that can only
  write it as F0 refuses it by name. An insert that states no usable feed leaves the
  fixed start values, and the operation says that its feed is a start value. So does
  less than 0.0005 mm/min: the stream of a program has thousandths, and a move at less
  would have no feed at all.
- **A blade and a form gauge** have only the plunge feed in their program, so a new
  one cuts at half of the feed that it states. "Suggested" gives the same. It is
  the safe side; a full feed there is a change of "Suggested" too.
- **Another insert, another material** can lower a feed that is still a start value:
  that of the kind, or that of the insert before in any material that it has a row
  for. So a feed that nobody typed goes down also after a material without a row.
  It raises none, because the document does not say who typed a number. #9497 stores
  that, so a faster insert can raise a feed there. An edit of the insert between two
  materials can leave the feed as it is; the warning names it.
- **An operation that feeds above its insert gets a warning** and never a
  refusal. It uses the chip load warning (`chip_pair`), so the gate, each post,
  the operation row and MCP show it. Its factor is held to the limit of that
  check, because above the limit the check refuses. A finding of the chip table
  stands first, and the two texts stand together. Two feeds that read the same in
  the unit of the document are no difference. A thread that posts as a cycle (G76)
  has no plunge feed in its program and gets no warning about it.
- **A feed so low that a lathe post can only write F0 is refused by the post**, by
  name. Centroid and Tormach wrote F0; they now refuse as the other lathe posts do.
  The limit depends on the post, its unit and its feed mode, so only the post knows it.

**Why.** The fixed 1200 mm/min gave F0.6 for an insert that states S2000 and
F0.15, and no check named it.

**Dropped.** A feed per turn as a stored parameter: a change of the project
file. A refusal above the insert: the maker of a saved job can have a reason.
A change of the feed when the user types another speed on the operation, or
edits the insert: the warning names it. A limit to the feed maximum of the
machine: the post refuses that by name already.

**Cost to change later.** The rule is in one file, `crates/app/src/turn_feed.rs`.
Nothing is stored, so no project file changes.
