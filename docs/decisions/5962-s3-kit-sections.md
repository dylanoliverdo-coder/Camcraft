# 5962 slice 3: groups without a header switch draw as the kit section

- Decided: `layout::group`, `group_open` and `group_tip` draw through the
  kit's `section_with_key` when the call has no header switch (`enabled` is
  `None`). The disclosure state key stays `("camcraft.group", title)`.
- Decided (owner): the kit section keeps its own height. The owner chose
  `section_with_key` (header 30 pt: the kit's `space_2` plus its
  `control_height` 28) over the kit's compact `editor_section` (24 pt).
  Pages are about 10 px taller per group. Measured on the review
  screenshots: on the Stock page at 1280 x 900 the Shape header to the
  Material header was 90 px before and is 100 px after, and the Profile X
  field (y 790 before) now needs a scroll; on the Tool list page at
  1280 x 720 the Export group (y 638 before) is now under the pane edge.
  Nothing becomes unreachable: the pane scrolls.
- Decided: one reader of a group's fold, `layout::fold_open` (form.rs):
  the kit's `bool` first, then egui's collapsing state of the old heading,
  then the default. `group_inner` (the carry-over), `group_body_shown`
  (#6369's summary under a closed group) and the ad hoc header in
  `start_exit_rows.rs` use it, so a summary never shows under an open kit
  group. Pinned by
  `kit_section_tests::a_summary_shows_only_under_a_folded_kit_group`.
- Decided: the old fold state carries over. The kit keeps the fold as a
  `bool` under the same key. When that `bool` is not there yet and egui's
  collapsing state of the old heading is, `group_inner` (layout/form.rs)
  writes the old open state one time. A group that the user folded stays
  folded. Pinned by
  `kit_section_tests::the_old_fold_state_carries_over_to_the_kit_section`.
- Decided: the shared test harness (`egui_app/test_harness.rs`) binds the
  kit's weight families before the first pass, as the app does. Without
  them, `group_inner` draws the old heading (egui paints no glyphs for a
  font family with no faces), so a bare page test would not test the kit section.
- Why: the owner decision of 6 Dec 2026 says to conform to SolidCraft. The
  kit function exists at the pinned rev, so no rev bump and no new dependency.
- Dropped: a group with a header switch keeps its own header drawing. The
  kit section has no header checkbox. This gap goes to SolidCraft as a
  proposal. The local drawing is deleted when the kit has it.
- Dropped: a summary at the right of the header line (as in the revD
  mockup). `section_with_key` has no summary or badge argument; the badge
  form is private in the kit.
- Dropped: the compact `editor_section` (owner decision above).
- Dropped: the ad hoc collapsing headers (for example the one in
  `start_exit_rows.rs`) stay for a later slice.
- Cost to change: low. One branch in `group_inner`.
