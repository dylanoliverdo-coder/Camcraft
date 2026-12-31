## #9636 - a face to size runs the feeds of its tool when nobody gives one

**Decided.** `FaceToSizeSpec` states a feed or none. For a feed that is missing, the
operation stores the start value that a face to size always had, 1200 and 300 mm/min,
with a mark that nobody gave it (`OpenFeeds`, one mark for each of the two feeds). What
runs is worked out where the operation is read (`open_feeds.rs`), as the speed is:

- the feed: the lower one of the stored number and the feed of the tool for the material
  in force (its row, else its own number);
- the plunge feed: the lower one of the stored number and a quarter of the feed, or of the
  feed of the tool where the user gave a higher one. It is rounded down to a whole mm/min.
- Neither is below 1 mm/min for a tool that states less, because a post can write less as
  F0. Under a given feed of less than 1 the plunge feed is that feed. A tool that states no usable feed: the command asks for the feed.

`model::operation_of` gives the operation as it runs, so each reader is right by default:
the path and its stamp, the checks, the page, the lists, MCP. A command that writes an
operation back starts from `model::stored_operation_of`.

- **Nothing moves the mark or the stored number for this rule.** The stored numbers go the
  way of each other operation, by the code that was there. So what runs is never faster
  than before, in any sequence, also where a mark is lost, wrong or old.
- **A door that hands over a feed gives it, whatever the number is.** The mark goes, also
  when the number is the one that runs or the stored one: a patch that names the feed, a
  number typed on a page, a feed per tooth, a suggestion that the user takes. In inches the
  number is that of the text, as nobody gave the one behind it. A door that edits another
  field says so (`EditOperationParams::beside_the_feeds`); one that forgets it gives the
  feed, as before this rule. An edit of the tool never moves a given feed. A change of
  material moves it where it equals the row of the old material, as on `main` (#8143).
- **A change of kind** drops the two marks where the other kind cannot have them (a drill, a laser
  cut), and undo gives them back. Since #9884 each new milling operation has the marks
  (`9884-start-feed.md`), and a face to size that becomes a pocket keeps them.
- An edit of a tool that the machine holds to its maximum speed is judged with the feed that
  will run with the new numbers. The refusal judges the speed and the feed of the rows as they
  land, after `follow_running` (#2015), never those of the table before it. So a stored
  `Unknown` row, and the one that the tool editor hands back, take the new numbers first. This
  holds for a given feed too: an edit is refused that `main` took in and then posted. An edit
  that `main` judged is judged: also where the hold moves only the old speed of a row.
- A copy, a duplicate and a cut recipe have the stored numbers and the marks.
- On the open page the draft has the stored numbers; the page shows those that run. In a
  merge with a changed document a mark belongs to its number: it stays only while the
  document has it too.
- The project file has the optional key `open_feeds`, with no version step, as `failure`.
  An older build ignores it: there the operation runs its stored 1200 and 300.
- An operation without a mark has the stamp that it had. With a mark the stamp has the feeds
  that run, so a changed row, tool or material makes the path stale.
- The recorded request `face_to_size` has the two feeds as a number or `null`. Both keys
  stay required, so each older request reads as before.

**Why.** The page and the tool filled in 1200 and 300. For a mill with S4000 F400 that is
three times its feed, and the command could not see that nobody gave it.

**Dropped.** Two earlier forms stored the lowered feed.
- The first one asked the number: a feed was a start value while it was one that its tool
  gives. The numbers of the tool change under it: a material without a row, an edit of the
  row, an import, two edits of a row that does not run, and a row that goes above 1200 and
  back left a feed that was too high.
- The second one remembered the number of before beside the lowered feed and moved it with
  each command. Each way that makes or changes an operation had to move the two in step: a
  move between setups, a paste, a duplicate, a deleted tool, two tools on one page, an agent
  under an open page and a recipe did not.
Also dropped: the same rule for the other milling kinds. They stay as they are (#9696). A
start value for the depth per pass and the stepover from the tool: MCP asks for both, and
the page shows them before the user adds the Face.

**Cost to change later.** The rule is in `open_feeds.rs`. #9497 has marks for more numbers
and can take its place; the stored numbers need no change then.
