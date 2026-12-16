## #7023 - Catalog Add and category counts stay in view at the initial width

**Decided.** The category row gives its count room first and cuts the name
to the room that is left (the full name shows on hover). The Catalog table
asks the name, type and holder columns for less room, never less than the
width of their own head, only when the columns do not fit the width. The
name keeps the most. The drawing column of a Catalog or library list, which
holds no drawing, takes no room. The mark column with the Add
button then stays in view. No control is hidden.

**Why.** At 1280 x 720 the table was 60 px wider than its pane. The table
scrolls sideways, so the last column with Add was cut to its first 12 px,
and the longest category name ran under its count.

**Dropped.**
- A fixed smaller minimum for the name column: it would shorten names at
  wider windows without need.
- Hiding the Gauge or Recipes column at a narrow width: this hides data.
- A wider library window: the window already fills the room left of the
  Properties pane.

**Known cost.** At 1280 x 720 a long tool name shows cut to about 80 px
(the rows do not change; a wider window shows it whole).

**Cost to change.** One function (`columns` in `list.rs`) and one row
function (`row` in `categories.rs`).
