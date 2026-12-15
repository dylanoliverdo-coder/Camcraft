## #5962 - The form seam's fields fill the kit row (slice 2)

**Decided.**

1. **Control order.** A seam row (`prop_row`, `prop_row_hint`,
   `prop_row_wide`, `text_row`, `auto_value`, `auto_opt`) lays its
   controls left to right, in the order the page draws them. This is the
   kit's order, and it is now also the Tab order on screen. Slice 1 kept
   right to left.
2. **Fields fill the column.** A seam field in a kit row takes the room
   that is left in the control column, as the kit's own fields fill
   theirs: `num`, `num_feed`, `num_plain` (and their `_row`, `_named`,
   `_by` forms), `num_narrow`, `num_unit`, `int_range_row`,
   `value_with_unit`, `drag_sized_row` and `text_row`. Never under 64 pt
   (the kit number field needs about 61 pt for "25.0 mm").
   A control drawn before the field (a check box, a dropdown) keeps its
   own width, so an Auto row's toggle and a height row's reference stay
   whole from the first frame on. Outside a kit row a field keeps its old
   width (`CTRL_W`, or 62 pt for `num_narrow`). `drag_row` keeps the width
   its caller gives.
3. **Controls after a field.** A row whose fields have other controls
   after them (an echo, a button, a unit word, a second field) keeps its
   fields at their old width, never more than the room left. That is known
   only after the row drew: on the first frame such a row is clipped, and
   it draws again at once when it ran past the column (one frame, once per
   appearance). The book (`layout/kit_fill.rs`) holds only these rows, and
   drops a row that was not drawn in the last frame (at the first kit row
   of the next frame; len pin). It holds no document data, so a document
   open needs no clear. Its key is the slice-1 row key (ui, label, count);
   the value is a flag from the last frame's layout, not a cache of
   document data, so the `doc_version` key rule does not apply. A row that
   runs past its column also widens the properties pane, so no page may
   have such a row: a walk over every tab of every operation page pins
   that the book stays empty
   (`op_page_names::no_operation_page_row_has_controls_after_a_field`).
4. **Text rows on the kit.** `text_row` draws the kit's text field
   (`text_field_reserving`) in place of a native `TextEdit` with the kit
   bevel. `kit_bevel` is deleted. `id_salt` keeps the field's identity
   (`push_id`). The `width` argument is the width outside a kit row only;
   every caller draws in a kit row, so it is unused there.
5. **Rows written for right to left.** Every row that drew in reverse
   on purpose (a `.rev()` list or a draw order chosen for right to left)
   draws in reading order now, so it looks as before: the height row
   (reference, then offset), the mesh frame vector (X, Y, Z), the helix
   row (field, then "deg"), the machined-side row (side, then the flip),
   the Graphics settings' line width (1 pt first), anti-aliasing (Off
   first) and quality preset (Performance first) radios, and the spindle
   speed row (field, then the rpm/surface toggle). `radio_pair` draws
   `second` first, so its callers do not change.
6. **Rows whose controls change sides (intended).** The rule: a row's
   main control starts at the left edge of the control column, as every
   one-control row does; a secondary control (a check box, a button, a
   note) follows it. A toggle that turns the value on or off comes before
   the value. So these rows now read differently:
   - the 48 `auto_value` / `auto_opt` rows (Auto, Default, No limit) and
     the tool's "Limit max rpm" row: the toggle is left of the value;
   - the Z and radial offset rows: the echo is left of the box, so the
     box is last and fills; the echo draws with `readout_before_field`,
     which leaves the box 64 pt and cuts a long echo in a narrow pane
     (full text on hover);
   - the dropdown-and-check-box rows (tool body assembly, lathe tool body,
     post script options, wire inspection, post dialog tabs): the dropdown
     is left, the check boxes right;
   - the cutting-data Material row: the dropdown, then Remove;
   - the tool holder's diameter and length rows: the value, then where it
     comes from;
   - the post dialog's End units row: the text, then the Clear button.
7. **Not intended, disclosed.** The post dialog's output-folder row now
   shows the Browse button left of the path field. `post_dialog_tabs.rs`
   is in open PR #6165, so this PR does not reorder it; the swap is two
   lines there or in a later slice.

**Why.** Owner decision of 6 Dec 2026 on #5962: conform to SolidCraft in
all cases, no local look-alike. The kit's text editors fill the width they
get, and the kit row lays out left to right. A fixed 96 pt field in a
300 pt column left most of the column empty and put the fields at the far
right, away from their labels. Left to right also makes the screen order
the Tab order.

**Dropped.** Equal shares for several fields, from the width the other
controls took last frame (a label after a field takes the room it is given,
so the measure crept for six frames and never settled in a narrow pane).
A pass discard on the first frame (a discarded pass gives the frame's
clicks to the controls a second time, decision of slice 1). Keep right to
left and fill (a field drawn first would take the whole column every
frame). A fixed 112 pt field (still
a local width, not the kit's rule). Changing the order of the 48
`auto_value` / `auto_opt` rows back to field-then-toggle (the hold logic
reads the toggle's response before the field, and the draw order is the Tab
order). Moving the dropdowns to fill as well (the choice module is not
this slice; dropdowns keep `CTRL_W`).

**Cost to change.** Small. The fill rule is one module
(`layout::kit_fill`): `controls` and `field_width`. The open row lives in
a thread-local cell (egui's temp memory boxes each insert), so a still
frame allocates nothing there; the book takes a row only when it first
sees it. A row with two fields counts as a row with a control after its
field. The visible changes are listed in points 6 and 7. Dropping the `width` argument
of `text_row` touches its 17 callers; a later slice can do it. In a narrow
pane a field and the controls after it can need more than the column: the
kit row clips the last control (in the right-to-left row the overflow ran
into the label column instead).
