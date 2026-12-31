## #9767 - A DXF profile on a casting asks when the casting moves beside a jaw

**Decided.** An operation on a DXF profile asks for a review when a turn of the setup
moves its stock and a jaw in that stock stands still. An operation on the stock itself
did this already (#9722). The profile lies on the stock and has a frame of its own, and
the question was asked in the frame of the part only.

| Change, with a jaw in the casting | Before | Now |
|---|---|---|
| A turn of the setup | the places turned with the casting, no note, the job posted | they turn, and it asks |
| The setup turned over | the XY stays, no note | asks: the casting is another way up over the jaw |
| A paste after such a turn | no note | asks |
| The same in a setup with a box of its own that takes the casting from the setup before it | no note | asks |
| A paste after a turn that takes a carried casting **off** the jaw, for an operation on the stock too | no note | asks |
| A move of the jaw or of the casting, an untag | asks | asks (pinned now) |

A profile on a box that stays asks nothing. So does one on a casting that turns with its
part, or that turns beside a vise.

**One reader.** `tag::leaves_a_fixture` answers for the three frames. The paste compares
the place of the stock (`Lay::stock_left_a_fixture`), so it does not depend on a frame.

After such a turn the document does not show the jaw in the casting any more. The copy knows
that it had one (`Lay::had_fixture`).

**What an operation on a profile cuts** (`bodies::sources`): the stock that the profile
lies on, and the stock that its setup takes from the setup before it. So a jaw that comes
into that stock asks. A paste asks too when a turn gave the setup that stock after the copy,
also with no jaw there: the copy was on one stock and is on two now. That is the strict side.

**The carried stock adds a question and takes none away.** A second stock can hide a change
at the first one: the lists of stocks are not equal any more, or the part that left the box
is in the other stock. So a paste reads the operation two times (`Lay::each`): with the
stock of its setup only, and with the two stocks. It asks when one of the two asks. A box
with the same name is the same box at a paste, also when its size changed.

**A turn from one turned pose to another** also asks for a tagged jaw that stands where the
casting is when the setup is not turned. That is the strict side, and an operation on the
stock does the same.

**Dropped.** To read the move of the profile only: a setup that is turned over keeps the
XY of the profile, and the jaw is then under another side of the casting.

**Cost to change later.** Small: the two functions.
