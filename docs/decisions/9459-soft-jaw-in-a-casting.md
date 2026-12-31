## #9459 - A change of a soft jaw asks the setup that cuts it out of a casting

**Decided.** A stock that is made from a model (a casting or a bar) no longer
hides a tagged body that is in it. When such a body gets a new version, moves or
turns, each operation on that stock gets its review note, and the post waits. The
rule is the one of a box stock (`bodies::sunk`): the solid of the body is in the
stock, or its box lies in the box of the stock.

**Why.** One setup cuts a soft jaw, and the next one holds the part with it. The
tag is for the next setup, so in the first one the jaw is no fixture and nothing
strikes it. The casting is raw stock only, so the gouge check does not read it. No
check was left: the old program posted after each of the three changes.

| Question | Choice | Why |
|---|---|---|
| Which note | That of #8811 for a new version, that of #8605 for a move and a turn | The question to the user is the same as on a box stock |
| Do the places go along with a move | No, the user is asked | The casting stands still, and nothing says that the operation cuts the jaw |
| A vise beside the casting or against it | Asks nothing | Its solids are not in the casting |
| A clamp in the box of the casting, for example in a window of it | Asks, one review click | An open mesh cannot say what is inside it, and a silent pass is the fault of this issue |

**Dropped.** To read only a casting with the raw stock mark: the user can set the
mark after the change of the jaw, and then no note is there.

**Cost to change later.** Small: one condition in `turn_places/bodies.rs`.
