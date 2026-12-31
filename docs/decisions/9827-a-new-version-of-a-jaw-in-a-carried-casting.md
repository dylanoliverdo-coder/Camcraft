## #9827 - A new version of a jaw asks in a casting that a turned setup carries

**Decided.** A new version of a fixture asks each operation that a move of the fixture
asks: also one whose setup takes the casting from another setup and holds it turned. A
jaw in the casting as that setup holds it is away from the casting of the first setup.
Before, there was no note.

**Not in this change: #9842.** Only the old shape of the fixture is read. A new version
that comes into the stock, or that grows into it, asks nothing, and the job posts. A move
to the same place asks.

**How.** `turn_places::version::placed_on` reads `castings::in_carried_stock` at the
place of the fixture, as `Changes::model` does.

**One question too many stays.** The question reads a fixture against the raw block. In
a second setup the parallels go up to the milled face (`SeatFixture`), and that is 2 mm
into the raw block. An operation of that setup on the stock asks then. It is the safe
side, one review ends it, and a test states it.

**Dropped.** To read the old place only for a carried stock: a jaw that comes into the
casting of a turned setup would ask nothing (#9754).

**Cost to change later.** Small: one line.
