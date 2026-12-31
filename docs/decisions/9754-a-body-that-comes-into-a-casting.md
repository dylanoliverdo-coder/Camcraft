## #9754 - A move is read at its two places, also for a stock made from a model

**Decided.** A move that brings a body into a stock that is made from a model (a
casting) asks for a review of the operations on that stock, as a move out of it does.
The share of the body was read at the old place only. So a jaw that was moved out,
confirmed and moved back to a different place gave no note, and the job posted.

| Change | Review note before | Now |
|---|---|---|
| A jaw or a part comes into the casting | none; the old program posted | asks |
| The casting comes onto a part or a jaw that stands still | none | the places go along, and it asks |
| A turn of the setup puts the casting onto a jaw | none | the places turn, and it asks |
| A paste, when a move or a tag brought a body into that stock after the copy | none | asks, also in another setup with an equal stock, turned or not |
| A jaw comes into a casting that a turned setup takes from the setup before it | none | asks |

In the tests of the second and the third row the gouge check held the post before
this change too. The note does not depend on that check.

A body that is clear of the casting before the change and after it asks nothing. A
vise that comes up to the casting asks nothing: its solids are not in it.

**One more case of the same kind.** The two readers (`castings::stocks_of` and
`castings::unnamed_stocks`) read a box stock too. So a body that is moved into a box
that holds a different part asks also. Before, only its next move asked.

**How.** `in_block::Moved` says what a command moves. The test takes the body, or the
block, at the place after the command, and nothing is written for the test.

**A stock is known by what it is**, and not by its name or its setup only. At a paste a
block of the same shape is the same one (`Lay::brought_in`): a setup that holds the part
turned has its own copy of it at another place. One equal stock is enough: that setup can
have a second stock.

**A setup that takes the stock over holds it in its own way**, and a fixture stands still.
So a fixture is tested at that place too, for the operations of that setup only
(`castings::sunk_for`). An operation of the first setup cuts the stock in another place:
parallels that go up under the part in the second setup ask it nothing.

**Dropped.** To read only the end place: a body that leaves the stock must ask too.

**Not in this change.** A new body that is imported into the casting, and a new
version of a body that gets larger and comes into it.

**File.** The readers of a casting are in `turn_places/castings.rs` now: `bodies.rs`
had more than 400 lines.

**Cost to change later.** Small: the two readers and `leaves_one_behind`.
