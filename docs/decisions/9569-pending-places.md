## #9569 - Places that are not applied follow the part

**Decision.** The places of an operation page (a hole list, a start point, the
ends of a slot) belong to the source on which the user made them. The page
remembers how that source lay. The document changes while the commands of a
frame run; as their first and last step, the page moves to where that source
lies now, with the carry of the stored operation (#8412). So the window takes a
click or a number only on a page that stands on the part. A page that waits to
be applied, and an Apply or a hole pick that waits in the queue behind an Undo,
move in the same way before they land; a list of "Detect holes" is read again.

**One question decides** (`PagePlaces::lies`): does the place lie on its source
as it is now?

- The source did not change: yes. Outlines count by their lines, not by their
  layer.
- A new version of the body, or another drawing: each hole has to be a hole of
  it (below), and the outline nearest to each point has to
  be the one that was there. So a change elsewhere takes no place away.
- Another tilted plane, another body, or a carry that is refused: no.

Yes: the place stays, and all places of the page stay together. No: the stored
places are back, and that is an edit of the page. So each way to a program lands
it, and the operation gets a review note: the post waits until the user picks
again or confirms. No status line is the only word about it. The note names what
was lost (holes, start, exit, tabs, or other points), and only a new place of
that kind answers it: a feed beside a point, a depth and another order do not. "Discard edits", and an Undo of the Apply that landed the loss, are
the user's own way back to the stored operation, so they leave no note.

**More than one body.** The page keeps the pose of each body and each drawing
that its Source names (`turn_places/lays.rs`). When all of them made the same
move, the places go along. When not, each place is tied to a body: the one with
the nearest outline, and also each one that is round the point, seen from above;
a hole to the plate that has it. A box round a body answers nothing. A body that
is farther away than Generate takes a start does not count.

With a stock as the Source, the side of the block counts too
(`turn_places/block_side.rs`): a start, an exit or a tab beside the block alone
stays while the block does, also when all the bodies in it make one move. When the
block makes that move too, it goes along: the corners of the block say it, not its
name. Beside the block and a body that moves, or beside nothing, it is lost. When
the stock alone gets another size, the start keeps its number and Generate judges
it: it takes it on a near side and refuses it by name on a far one, as for a stored
start on `main`. In a stock with one part, all places belong to that part, as
the stored ones do (#8412). The places of a page are one, so they go along when their
bodies made one move, and they are lost with a note when these went apart or a
place is on two bodies.

Each kind of Source, and what its page does (tests in `op_draft_*.rs` and in
`turn_places/draft_tests.rs`):

| Source | Its places belong to | What moves them | Test |
|---|---|---|---|
| `Entity`, a body | that body | the body, its setup | `a_page_follows_its_own_body_and_no_other_one` |
| `Entity`, a drawing | that drawing | the drawing, its stock face | `both_ends_of_a_pending_slot_go_with_the_profile` |
| `Entity` or `Selection`, a stock | as `Stock` | as `Stock` | the rows of `Stock`: one function reads both (`stock_of`) |
| `Stock`, made from a model or round one part (`Part::One`) | that part | the part, the setup | `a_list_under_the_stock_as_source_goes_with_the_part` |
| `Stock`, made from another model now | no part any more | lost, with the note | `a_stock_that_is_made_from_another_body_takes_no_pending_place_along` |
| `Stock` with two parts (`Part::Unknown`, no name) | the part on which each place lies | each part by itself, the setup | `a_slot_in_a_stock_with_two_bodies` |
| the same, a start on the side of the block | the block | the block | `a_start_on_the_side_of_the_stock_stays_with_the_stock`, `both_blocks_move_and_the_start_stays_with_the_stock`, `a_start_near_the_stock_and_a_block_is_lost` |
| `Stock` with a tagged body only (`Part::Unknown` with names) | the tagged body on which each place lies | that body; a turn of the setup does not turn it | `a_tagged_body_in_the_stock_takes_its_places_along` |
| `Stock` without a body (`Part::Unknown`, no name) | the setup | the setup | `a_stock_without_a_body_turns_with_its_setup` |
| `Selection` on one body | that body | the body, the setup | `chains_of_sources_and_moves`, and the doors of `op_draft_turn_doors.rs` |
| `Selection` on two bodies | the body on which each place lies | each body by itself, the setup | `a_start_goes_with_the_body_on_which_it_lies`, `chains_of_two_bodies_in_one_source` |
| the same, places on both | both bodies | their common move; else lost, with the notes | `places_on_two_bodies_that_go_apart_are_lost`, `a_hole_list_over_two_plates` |
| `Selection` on two drawings | the drawing on which each place lies | each drawing by itself, the stock face | `a_start_goes_with_its_own_drawing` |

**Another Source.** A list belongs to the source on which it was made, until it
is applied or made again. The same part by another name (its edges, the stock
round it) is the same source. Another plate that has a hole at the same place is
not. An operation whose hole list is not
on its Source gets a review note, by each command that gives a Source: "Detect
holes", a list that is on the Source, or the user's confirmation answers it. A
hole of the Source counts when its axis is there within 0.02 mm, the tolerance
of the recognition, and one step of it has the radius of the list; a thread may
differ by its pitch. A cross hole counts by its depth too. A drawing is
no Source of a hole list: a Drill and a Bore refuse it, and a Thread does not
generate on it. The ends of a slot
are typed numbers and are posted as the page shows them; Generate judges a start
point that is far from the path.

**The landing** (`turn_places/landing.rs`). An edit of a page says on which source
its places were made. When the operation has another Source by then, and the edit
does not give it, each place has to lie on that Source, by its meaning:

| Place | It lies on the Source |
|---|---|
| a hole of a list | on a hole of it |
| a start or an exit that Generate moves to a wall, an edge, a hole, an end or a corner | as near as Generate takes it (`machining2d::pick_reach`) |
| a start or an exit where the tool enters (Adaptive, Offset, Circular, 3D Pocket), and the threading point of a wire | in the plan of a body of it, or on its outline |
| slot ends, a round centre, tabs, action points, wire points, ends that an edge keeps | the same |
| a probe target, an electrode position, an entry hole, a place in a tilted plane or of a lathe | never: nothing says where it lies there |

A place beside the part on purpose, as an open slot end, is lost under another
Source, because it is not certain that it was meant for it. Else the stored
places stay and the note comes. The
same function judges the other places when the page gets a new one under another
Source: a new first hole does not make the list a list of that Source. A kind that
the user did not touch is always the one of the document. So no door has to be known: an agent, an Undo and a pick that waits
in the queue are judged at one place. A detected list of the Source before is not
stored; the line says so.

Three things can change under a page. What the page does, and the tests:

| What changes | Before the edit | Between the edit and Apply | By an Undo or a Redo |
|---|---|---|---|
| the stored Source | the page shows the new one, and the edit is made on it: `holes_that_are_picked_on_the_new_source_stay`, `a_list_of_the_source_before_does_not_land` (picked again) | the landing judges: `a_list_of_the_source_before_does_not_land`, `a_start_of_the_source_before_does_not_land` | the same: `a_list_of_the_source_before_does_not_land` (two Undos), `a_queued_pick_of_the_source_before_does_not_land` |
| the pose of a body | the page is read where it lies: the doors of `op_draft_turn_doors.rs` (a turn, then the edit) | each place goes with its body, or is lost: `a_start_goes_with_the_body_on_which_it_lies`, `a_drill_on_a_stock_with_two_plates_follows_or_waits` | the same: `chains_of_two_bodies_in_one_source`, `chains_on_a_plate_whose_holes_change_places` |
| the shape | the edit is made on the new shape: `chains_of_sources_and_moves` | the place stays where its outline or its hole stayed, else it is lost: `a_new_version_keeps_a_start_where_nothing_changed`, `a_new_version_without_the_hole_of_the_page_waits` | the same: `chains_of_sources_and_moves` |

**The notes** are review notes that a project file has already. So the file
needs no new version, and an older file opens and posts as before.

**Agents.** Each tool that is not on the list of the tools that only read waits
until a number that is being typed is in the page. The list is at that door and
says nothing about approvals. A tool that nobody classed waits.

**Dropped.** To apply the page before an Undo: it adds a step to the history,
and the Undo then takes the edit back instead of the turn. To drop every edit:
it loses numbers that have no place. To go back to the stored places with a line
in the status: Generate writes over that line. To compare outlines by their id:
it names the layer. To keep the places that lie on the part beside one that does
not: a later step, because it is comfort and not safety.

**Cost to change later.** One function (`PagePlaces::follow`), the question
above, and the lists of places in `take_places` and `points`. A new kind of
operation fails a test until it has a line there or is named with its reason.
