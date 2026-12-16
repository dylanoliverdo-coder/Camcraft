## #5957 - the Viewport toolbar page on the kit's blocks and buttons (slice C)

**What was decided.** The Viewport toolbar page draws its two blocks, "On
the toolbar" and "Add a button", as the kit's settings blocks. The Left,
Right, Remove and add buttons are the kit's buttons (small, and enabled or
disabled for the add buttons). The local `row` seam is no longer used by this
page. The two blocks now have a help line, which the search also reads. The
page keeps its own edit logic (`viewport_toolbar::shift`, `remove`, `add`):
every edit is held by the snapshot and written by Apply or OK.

**Why.** Owner decision of 6 Dec: conform to SolidCraft in all cases. The
kit has no ordered list with move buttons, so the rows inside the block are
a line of one label and the kit buttons.

**Dropped.** A kit-owned reorder list: the kit has none at this rev. The
Appearance page waits on the kit gaps on #6159. The About page has no
setting and nothing to apply.

**Cost to change.** Low: one page file and its tests.
