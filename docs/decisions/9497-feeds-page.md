## #9497 - the feeds page says where the values come from

**Decided.** The material is stated in one place, on the Stock page. The feeds page has one quiet line in
its place: "Mild steel · values from the tool". A click on it shows the stock.

- **The line** says "start values" where the operation runs less than its tool gives, and "the feed of before"
  where a row left a lower feed. It names the feed that the tool gives. Where the tool has a row for the
  material, it also says how that feed gets in: "Use suggestion" or a typed feed. In the other cases it says
  "general values of the tool" (no row for the material) or "the tool states no feed". It says nothing of a
  feed that somebody gave, because an operation does not remember who gave its numbers.
- **Another setup of the same piece states the material:** the line names it. "The stock has no material.
  Setup1 says Mild steel for the same piece."
- **A tool without values for the material** has a warning with what runs and what the chip table suggests.
  Issues has one row for each such tool. The post goes on.
- **"Use suggestion"** writes the suggested speed and feed in this operation alone. Nothing follows it
  later. A plunge feed that the user gave stays as it is, also where it is over the suggested feed: the
  chip load check judges it as before. "Save in the tool" is what the tool library does when the user types
  the suggested speed and feed in the row of that material and applies it: the same limits, the same command,
  the same words for a held speed. "Apply suggestion" of before wrote the general values, and the next material
  ran them.
- **A Drill, a Thread and a turning operation** take their numbers from their tool, so they keep "Apply
  suggestion" as it was. An insert keeps the list for its tool material, because the library has none for it.
- **A draft in the tool library** is not lost: the two buttons wait for it, and "Open the tool" asks as each
  other way to that window does.
- **The rows of the group start at one left edge.** A label that is wider than the label column moved its
  own field, so the labels are short: "Operation speed", "Surface speed", "Feed per tooth", "Suggested speed".
  A screen reader and the search still have the long names. "Operation speed" is the same number field as
  "Spindle speed"; without a speed of its own it shows that of the tool, as "5889 rpm (tool)", and "Clear"
  stands behind the number. An emptied field no longer clears it. Each label says on a hover what the value is
  and what a change of it changes.
- **An operation that runs the suggestion** has no warning: nothing is left to do.
- **The list on the Stock page** has the materials only. Where the stock states none and the document does,
  the field shows it with the word "(document)". Undo takes a material away again, and `set_stock_material`
  with `null` does it for an agent.

**Why.** The page asked for the material a second time, and a user could not see whose numbers he had.

**Dropped here.** The larger form, in which a typed surface speed and a typed feed per tooth stay with
another tool, and the depth and the stepover come from the tool. It is a change of its own.

**Cost to change later.** The words are in `operation/recipe.rs`. Nothing is stored.
