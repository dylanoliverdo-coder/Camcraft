## #5957 - the Graphics page on the kit's segments and check boxes (slice B)

**What was decided.** The Graphics page draws the line width, the
anti-aliasing and the preset as the kit's `segmented` choices on the kit's
settings block, and the ground shadow, the ambient occlusion and the origin
names as the kit's `checkbox`. The local radio and `check_row` rows of this
page are gone. An anti-aliasing count that the device does not offer stays
visible and disabled, with its reason on hover. The Appearance and the
Viewport toolbar and About pages are not in this slice.

**Why.** Owner decision of 6 Dec: conform to SolidCraft in all cases. The
kit has no radio row; its segments are the choice row of its own pages.

**Dropped.** The per-preset hover tooltips: the row help names both
presets and says that Quality can draw a large model more slowly. The
help text of the three check rows is no longer searched: the kit's
`checkbox` matches its label only, as on the slice A pages (Updates, AI,
Tools and import). A search for "floor" no longer finds Ground shadow.
The kit's check box is one target, box and caption, and carries the
wireframe reason on both (pinned). A click on the chosen segment runs no
pick (pinned).

**Cost to change.** Low: one page file and its tests.
