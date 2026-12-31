## #10144 - A casting that comes round a jaw of another setup asks the operation on the part

**Decided.** When a step puts the stock of a setup round a fixture of another setup, each
operation that cuts this stock asks for a review, also when its places are on the part. The post
is held until the review. The note is the one of the step: a move or a turn (`LOOSE`), or a new
version (`VERSION`).

**Why.** #10111 reads the jaw when the jaw changes. Here the jaw stands still and the casting
changes. The operation names the part as its source, so no step read the casting for it. The
gouge check reads no fixture, and the strike check of a setup reads the fixtures of that setup
only.

**The steps.** A move of the casting, a new version of it, and a turn of the setup. The turn is
repaired here too: the issue let the worker choose, and the turn has the same function.

**How.** `turn_places/round.rs`. The command gives the stock as the step leaves it, and the
fixtures are read where they stand. So a square stock that is fitted again after a turn is read
with its new size. A setup that takes the stock of the setup before it reads the fixture against
that stock as this setup holds it, and only there.

**Only the stock after the step is read**, as in #10111. A jaw that is in the casting before the
step and after it asks: the cut can meet another part of it.

**What stays silent.** A casting that does not reach the jaw, or only touches it. A jaw of the
setup of the operation: the strike check reads it. A vise or a plate that CamCraft made (#9881).
An operation on the jaw itself, or on a stock that is made from it.

**A box stock counts too.** The box of a document with one part goes along with that part, and
the operation cuts it in the same way as a casting.

**A box below a setup that stands still.** Setup2 takes the box of Setup1, and only Setup1 turns.
A casting turns with the part, so Setup2 sees the same block and nothing asks. A box is fitted
again, or it stays in the axes of Setup1 when the document has a second part. Then Setup2 gets
another block, and it is read as Setup2 holds it. This also holds for the box of a setup that is
linked to the one that turns: the command gives the stocks of all setups that turn.

**Dropped.** To turn the check round and read the step back on the fixture, as
`in_block::Moved::Block` does. It cannot state a new shape, or a box that is fitted again.

**Not in this change.** A new stock from `SetStock`, a link of two setups, and the delete of a
setup can also give an operation another stock with a jaw in it. No command of that kind reads
the places of an operation on the part.

**Cost to change later.** Small: one module, with one call in `Changes::model`, one in
`Changes::setup` and two in `version::asked_by`.
