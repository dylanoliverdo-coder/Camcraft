## #788, #7910 - The part turns in the vise, and the stock goes up on parallels

**Decided.**

- **The vise stands, the part turns.** The Stock group has "Part turned" (0, 90, 180 or 270 degrees) and "Turn over"
  (about X or Y). They work before any vise is there. The part turns about its middle from where it lies, and the
  stock that follows it turns with it.
- **One command, one undo step** (`TurnInVise`): the turn, and each built-in vise that holds the stock closed on it
  again. A vise keeps its own turn and its height under the stock, and goes along its jaws with the middle of the stock.
  The parallels in it keep their height, because they are real bars; only their gap changes.
- **The user sees what changed.** The status line and the row of the vise give the old and the new jaw opening, the height
  of the parallels with their old and new gap, and how far the stock stands over the jaws. The line on the row stays until
  the next step or an undo.
- **A typed opening is not written over.** When the jaws are not at the width of the stock, the turn is refused with both
  numbers: open them to the stock first.
- **Refused by name when it cannot be right**, and then nothing moves: a tilted vise, a vise that does not touch the
  stock now, a vise on the grid of a plate, a turned stock that is wider than the vise opens, a part that would lie at
  another height or tip, and steel in the vise that does not turn with the part.
- **On faces, not on edges.** A turn in the vise after which a jaw would meet an edge of the stock is refused by name,
  with what to do. The contact is judged (`vise_grip::on_faces`): a round stock turns by any angle, a hexagon by 60
  degrees, a block by quarters. A box stock is made square again round the turned part, and the block in the vise is not,
  so it is judged as it stands turned. A vise that already holds a block by its edges ("Put the part in the vise" does
  that, as before) gets no good word, turns with no part and follows no stock. The post is not held for it, as before.
- **Other fixtures stay and are named** in the status line and by MCP (`not_moved`). An imported fixture has no seat that
  the document knows. A stock that waits for an operation of an earlier setup is not known: the part turns, the vise
  stays, and the seat check says so.
- **The other turn rows and MCP `turn_part` do not change.** They turn the part only. `turn_part` has `in_vise` for the
  new command.
- **"Above the jaws"** on the row of a vise is how far the stock stands over its jaws. A typed height puts a pair of
  parallels under the stock, or changes the pair in this vise, and the vise goes down (`RaiseInVise`, MCP: `set_vise`
  with `above`). The stock, the work zero and the operations do not move. The height that the vise floor gives takes the
  pair out.
- **A small grip is normal.** Jaws with a step or with stamped teeth hold a few millimetres. No check asks for more.
  A vise with a grip step shows its height, and takes no parallels.
- **A vise that CamCraft placed goes with a changed stock** (`StockInVise`), in the undo step of the stock, when the
  stock is changed on the setup page. So a program can post, or be held, where it was not before: the vise closes on the
  new stock. A document that names no setup does the same.
- **Who placed it is on record.** Each placement by the program (the fit of a new vise, "Put the part in the vise",
  parallels under the stock, a turn, a follow) writes on the vise what stands then (`fitted` in the file,
  `vise_print::Fit::Vise`): a number for this vise, the place and the very mesh of the vise and of what is
  between its jaws, and the surface of the stock. A typed opening or place, a turn of the vise, a locate, a mount on a plate,
  an import over it, and each of these or a deletion on the steel in it end that placement in the same step, also with the
  number that stands there already. An undo does, and so does a new placement by the program. The numbers are compared
  too, for a door that does not know of the record (a script). A file from before has no record: its vises stay.
- **Built in, or steel of the user** (`vise_print::built_in`). A vise or a pair is built in while its mesh is the one that
  its sizes make. An import over it leaves the sizes and puts another shape there, so the sizes say nothing of it: the
  page shows its place and no number, there is no word on a hold, it follows nothing, a turn leaves it where it is and
  names it, and "Put the part in the vise" and "Above the jaws" are refused with the way out. The seat check of the post
  is not changed.
- **Whose the parallels are is written on them** (`vise_print::Fit::Steel`), by the step that makes them: the number of
  the vise that they were made for, and how they stood. No step writes that mark on a thing that stood there before. So
  bars of the user with the same place and the same sizes are the user's: bars that stood there before the vise, a pair
  that was deleted and made again, a pair from the fixture library. The mark is saved with the pair, and the undo of a
  deletion brings it back with the pair. A command of the user that names the
  pair ends it for good: a place, a mount on a plate, a size, an import, a mark as a fixture, also when no number changes by it.
- **The stock is never refused for a vise.** A vise that cannot hold the new stock stays, the status line says why, and
  the seat check of #8378 holds the post. MCP `set_stock` and scripts move no fixture.
- **A step is tried out on a twin of the document first** (`document_copy::twin`, `commands/rehearsal.rs`), and judged
  there as a whole setup: no two fixtures in one space that were not so before, and the seat check has nothing against a
  vise that moved. A refused step leaves the document as it was, the count of the stock included. The step names each
  fixture that it moves.
- **The page claims little.** It has a good word on a hold ("automatic" in the jaw opening, "Grips ... of stock", "On
  parallels", "On the step of the jaws", "on the floor") only when all of this is so: the seat check has no finding there,
  the vise stands as the program placed it, the setup starts from a plain box, the jaws meet flat faces of it, and nothing
  stands in the steel of the vise. For each other stock the lowest place between the
  jaws does not say what carries it. Then the page has the numbers of the vise and the words of the check, and no more.
- **A vise with nothing in it takes no part in a turn.** Two vises that hold one part are judged together.
- **Only what the program put into a vise goes with it.** A turn, a follow and "Above the jaws" move or take out only the
  parallels with the mark for this vise. Other steel between the jaws or at their ends, parallels that a second vise has
  too, and a pair that is the stock of a setup, stop the step by name. The pair is taken out with the delete that the user
  has, so nothing goes that a stock or an operation names. "Put the part in the vise" is the step of the seat check: it moves the parallels in
  the vise, as before, and takes nothing out.
- **The machine table.** When the vise ends below the table, or a height can take it there, the field says so with the
  words of the parallels dialog. The line of a step says it too. It is a warning, as in that dialog.
- **The page says each hold of its fixtures**, in the words of the Issues card, with the same buttons. The button of a
  built-in vise is "Put the part in the vise", on the page and in Issues. Other steel keeps "Seat on the stock".
- **"Grips ... of stock"** (the line above the buttons) is how much of the height of the stock stands between the jaws. It is a fact, not a check.
- **"Jaw opening" has no Set button.** The number lands when its field is left, as each number of the setup page does.
  "Open to stock" stands there while the stock asks for another opening.
- **A stock that a vise holds only turned** is offered "Turn the part 90 degrees and place" in the vise dialog: one undo
  step. The dialog says where the vise then stands, from the step itself, or why the step is refused. A stock that it
  holds neither way names the smallest listed vise that can be placed on the stock as it stands, of the kind that is picked if there is one. Each one is tried out
  as "Choose" and "Place" put it there.
- **A sentence on a hold comes from the seat check of the state that it speaks of** (`seat_check::facts`), or it is not
  said. That goes for the line of the last step too, for what the stock lay on before, and for the vise dialog.

**Dropped.** A word on the hold of a stock from a model or of a machined stock: it needs a new geometry of what carries
the part. A refit of the vise by each turn of the part, also from the older rows and MCP: a client that turns the part
does not expect a fixture to move. A mark alone (yes or no) for a fitted vise: each door that moves something would
have to clear it, and one that forgets writes over a placement of the user. So the numbers are compared too. Numbers alone
to say whose a pair is: two pairs can be equal. A copy of the document through the project file: it
costs a save and an open for each click. A note under Cut Z of a Face that reaches the jaws: it is a row of the operation page.

**Cost to change later.** Small: the commands `vise_refit`, `vise_follow`, `vise_raise` and `vise_turn_place`, and their rows.
