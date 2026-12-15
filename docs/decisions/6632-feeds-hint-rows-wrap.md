## #6632 - The Feeds tab's Suggested, Spindle and Feed read-outs wrap

**Decided.** The three read-outs of the suggestion on the Feeds tab
("Suggested", "Spindle", "Feed") use the seam's wrapping read-out
(`list_row_wrapped`) in place of `list_row`. A read-out that is wider than
the control column of its row now breaks onto a second line, and the kit row
grows to hold it. At 1366 px the Suggested line of the seeded part
("Vc 185 m/min · fz 0.030 mm") ran to x 1379 while its row clips at 1344;
it is now painted whole.

**Why.** Apply writes these numbers, so each one must be readable in full
(the issue's Done means). Wrapping keeps every number on the screen without
a hover, and it needs no new widget: the seam already has the helper.

**Dropped.**
- A truncated read-out with the full text in a hover: the user would still
  not see what Apply writes without a hover on each row.
- A wider control column or a smaller font for these rows: it changes the
  layout of every seam row, or of only this page, for one long line.

**Cost to change.** Three call sites in `feeds_page.rs` and the
`layout_page_feeds_suggestion_at_1366` test. Put `list_row` back to undo it.
