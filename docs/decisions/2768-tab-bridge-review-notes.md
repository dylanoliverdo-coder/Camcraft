## #2768 - The notes of the #2705 reviews on the Contour tab bridge

**What was decided.** Each note of the second review of #2705 (rounds 2
and 3) gets an answer and a pin:

1. **Acute inside corner (kept).** A ring corner sharper than about 75
   degrees near a tab end keeps its hold: the loop is held by name and
   cuts nothing under the tab top. Pinned by
   `an_acute_inside_corner_beside_a_tab_holds_the_loop_by_name`.
2. **NaN span in `tab_kerf::core` (hold, not refuse).** `core` skips a
   piece only for no length or no window. A NaN window keeps the whole
   piece (`f64::max` and `min` keep the number), and a NaN length is not
   skipped. `kerf_gap` reads any NaN as a touch (0), so `tab_clear` holds
   the loop with its `tabs:` note. The operation is not refused. Pinned by
   the three tests of `tab_kerf_tests.rs`.
3. **Tabbed levels off the depth grid (fixed).** `tab_clear` read a ring
   against the tabs of another ring only when the two rings shared a
   tabbed level, by exact Z. A ring that stops on a shelf at an off-grid Z
   under the tab top shares no level with a deep ring beside it, so neither
   was read against the other: no note, and both tabs cut on the shape
   mask. Now every ring that is cut under the tab top is read against
   every tab of the band. A ring that stops above the tab top is still not
   read (`a_ring_that_stops_above_the_tabs_does_not_hold_another_loop`).
   Pinned by `a_ring_cut_at_an_off_grid_tabbed_level_holds_the_tab_it_reaches`
   (red on main) and `tabbed_levels_off_the_depth_grid_hold_like_the_grid`.
4. **Tests that were missing.** Arc and Tangential leads with the neck
   check, and the pick at (28, 18): pinned by
   `arc_and_tangential_leads_keep_each_tab_or_hold_the_loop` and
   `a_tab_that_ends_on_the_far_corner_of_the_notch_floor_holds_the_loop`.
5. **Module doc of `tab_kerf.rs`.** It now says that the skipped part
   takes at most the first D/2 of the core adjacent to the end kerf, and
   that the W + D window of `tab_bridge` includes it.

**Why.** (1) The hold is safe: the part stays held, and a note says
where. Taking it away would turn a hold into cuts at the tabbed levels,
and the test meter (`common::tab_neck`) reads outside contours only, so no
test could prove that an inside tab at an acute corner still joins the
slug. Near such a corner the slug is narrower than the tool, so part of
the tab joins nothing. (2) A NaN cannot reach `core` from a valid
operation (`validate` refuses a NaN tool or tab, and `fit_tabs` holds a
tab window that is not a length). Where one still does, a named hold is
the safe answer and keeps the rest of the operation. (3) A cut at any
level under the tab top takes the material from that level up to the tab
top, and the tab stands over that whole height; the exact-level match was
a wrong output (a tab cut with no note).

**Dropped.** (1) A sharper read of the acute corner (the disc of the
other leg against the slug, not against the tab line): it changes output
toward fewer holds, with no meter to prove it. (2) Refuse the operation
on a NaN span: it refuses a program that is safe with the loop held.
(3) Read only rings cut at or below the tab's own lowest level: a ring
that stops on a shelf between the tab's floor and its top also cuts it.

**Cost to change.** Small. (1) needs an inside-contour neck meter first.
(3) is one line in `tab_clear::fit_band`.
